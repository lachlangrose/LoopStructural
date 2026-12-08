# Tasks: Native tetrahedral mesh with fast element lookup

**Input**: `specs/014-native-tetmesh/` (`spec.md`, `plan.md`)
**Prerequisites**: `plan.md` (required), `spec.md` (required for the user stories), spec 013 stages S1 and S2 merged (the common crate `packages/loop_common_core` with its `mesh` module exists)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Orchestrator notes

- Run this file with the spec-orchestrator skill. It has the rules for the
  worktree, the sub agents, the checks and the commits.
- Waves: 12. Tiers: [S] = simple model, [M] = standard model.
- Do not start a task with "Blocked by".
- Start condition: T001 checks the shapes of spec 013. If one is missing, the task stops and reports. Nothing else starts then.
- Constitution rules for every task: `///` doc comments on public Rust items; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass; new Python (the tools) has numpy-style docstrings, type hints, py39 syntax, Black (line length 100); the public `GeologicalModel` API does not change; merge gate `pytest` and `ruff check LoopStructural packages`.
- Rust commands run from the repository root with `-p loop-common-core` (workspace of spec 013). Run each test command also with `--features parallel` in task T023. The `Done when` of a test task names the test file with `--test`.
- Order of the stages differs from `plan.md` D13: the split grid (T010, T011) and the TetGen reader (T012, T013) come BEFORE the lookup, because the lookup tests need real meshes. The content of each stage does not change.
- Module layout rule (T005): the fields of `TetraSupport` are `pub(super)`, so that `impl TetraSupport` blocks in the sibling files `split.rs`, `lookup.rs`, `quality.rs` and `p2.rs` can use them. The mesh module has no `unsafe` and no panic for bad data.
- The open points OP1 to OP10 of `plan.md` have defaults. The tasks use the defaults. OP2 (TetGen fixture): T003 makes a stand-in set; SC-003 stays unconfirmed until the maintainer supplies real TetGen files. No task is blocked.
- Python tools (T002, T003, T004) need `numpy` and `loop_common`. Run them with the project Python. They are by-hand tools and have no pytest test.

## Phase 1: Setup, references and baseline

- [x] T001 [P] [Setup] [M] Check the start condition (spec 013 shapes) and open `measurements.md`.
  - Files: `specs/014-native-tetmesh/measurements.md`
  - Needs: none
  - Wave: 1
  - Done when: `measurements.md` has the section "Start" with one line for each item below (found / missing); or the task stops and reports what is missing.
  - Context: These must exist on the base branch: `packages/loop_common_core/src/mesh/mod.rs` with `Order`, `Location`, `TetraSupport`; `loop_common_core::RigidTransform` (`to_local`, `to_world`, `vector_to_world`) and `StructuredGrid3D { origin, nsteps, step_vector }`; the feature `parallel` in `packages/loop_common_core/Cargo.toml`; the crate has no dependency on `pyo3`, `numpy` or `wasm-bindgen`.
    Also run `git grep -n -w Search -- '*.rs'` and list each use outside `packages/loop_common_core/src/mesh/` (the type `Search` goes away in T005). If a file outside the mesh module uses it, write it in "Start" and stop.
    If anything is missing, write nothing else and stop.

- [x] T002 [P] [Setup] [M] Write the reference export tool and the reference data (SC-005, SC-008).
  - Files: `packages/loop_common_core/tools/export_mesh_reference.py`, `packages/loop_common_core/tests/data/split_reference.json`, `packages/loop_common_core/tests/data/shape_p1.bin`, `packages/loop_common_core/tests/data/shape_p2.bin`
  - Needs: none
  - Wave: 1
  - Done when: `python packages/loop_common_core/tools/export_mesh_reference.py packages/loop_common_core/tests/data` writes the three files, and `ruff check packages/loop_common_core/tools` passes.
  - Context: `def main(out_dir: str) -> None` (numpy docstring). Use `from loop_common.supports import TetMesh, P2TetMesh` (see `packages/loop_common/tests/test_structured_support_reference.py` for the constructors: `TetMesh(origin, nsteps_cells, step_vector)`, `P2TetMesh(origin, nsteps, step_vector)` where `nsteps` counts NODES).
    `split_reference.json`, closed keys: `{"grids": [{"name", "origin", "nsteps", "step_vector", "p1": {"nodes", "elements", "neighbours", "pairs", "face_nodes", "face_normals"}, "p2": {"nodes", "elements"}}]}`. `nsteps` = nodes per axis. `neighbours` border value `-9999` is written as `-1`. `pairs` = `shared_element_relationships`, `face_nodes` = `shared_elements`, `face_normals` = `shared_element_norm` of `TetMesh`.
    Five grids (nodes per axis): `unit` origin `[0,0,0]` nsteps `[5,5,5]` step `[1,1,1]`; `aniso` origin `[10,-3,2]` nsteps `[7,5,4]` step `[0.5,2,1.5]`; `small` origin 0 nsteps `[3,3,3]` step 1; `rect` origin `[-3,2,1]` nsteps `[7,5,4]` step `[2,0.7,1.3]`; `thin` origin 0 nsteps `[9,9,3]` step `[1,1,0.001]`.
    Binary files: little-endian float64, for grid `aniso` only, 10 000 points from `numpy.random.default_rng(14)` uniform in the box of the mesh. Skip a point whose smallest barycentric coordinate is below `1e-6`. Record for each kept point: `x y z`, `bary[4]`, element index as float64, `N[10]`, `dN[10 x 3]` (row-major). P1 file: `N` has 4 values then 6 zeros, `dN` the same. Use `evaluate_shape` and `evaluate_shape_derivatives` of the P1 and P2 meshes. Write the kept count as a float64 in the first 8 bytes of each file.

- [x] T003 [P] [Setup] [M] Make the stand-in TetGen fixture and its conversion tool (OP2, story 2).
  - Files: `packages/loop_common_core/tools/convert_text_mesh_to_tetgen.py`, `packages/loop_common_core/tests/data/tetgen/box.node`, `packages/loop_common_core/tests/data/tetgen/box.ele`, `packages/loop_common_core/tests/data/tetgen/box.neigh`, `packages/loop_common_core/tests/data/tetgen/README.md`
  - Needs: none
  - Wave: 1
  - Done when: `python packages/loop_common_core/tools/convert_text_mesh_to_tetgen.py packages/loop_common/tests packages/loop_common_core/tests/data/tetgen/box` writes the three files; `box.node` header is `752 3 0 0`, `box.ele` header is `2582 4 0`, `box.neigh` header is `2582 4`; `ruff check packages/loop_common_core/tools` passes.
  - Context: `def main(src_dir: str, out_stem: str) -> None`. Inputs: `nodes.txt` (x y z), `elements.txt` (4 node indices as floats, 0-based), `neighbours.txt` (4 element indices as floats, `-1` = border) in `src_dir`. Read with `numpy.loadtxt`, cast indices to int.
    TetGen text: lines `index x y z` with index from 0 (`.node`), `index n1 n2 n3 n4` (`.ele`), `index a b c d` (`.neigh`); header lines as in "Done when"; coordinates written with `repr` precision (`%.17g`). `box.neigh` neighbour `i` must be across the face opposite node `i`: if the source columns do not follow this rule, recompute the table from the faces and write that (the Rust reader rejects a table that disagrees).
    `README.md`: say that the set is a STAND-IN made from `packages/loop_common/tests/*.txt`, and that SC-003 needs a real TetGen set: a box 100 x 60 x 40, `tetgen -pqnA -a4000 -q1.2 box.poly` (the maintainer supplies it). Rule: the stand-in set is not evidence for SC-003.

- [x] T004 [P] [Setup] [M] Write the Python lookup baseline tool and record the baseline (OP7, SC-001, SC-002, SC-007).
  - Files: `packages/loop_common_core/tools/measure_lookup_baseline.py`, `specs/014-native-tetmesh/baseline.json`
  - Needs: T003
  - Wave: 2
  - Done when: `python packages/loop_common_core/tools/measure_lookup_baseline.py specs/014-native-tetmesh/baseline.json` writes the file with all keys below; `ruff check packages/loop_common_core/tools` passes.
  - Context: `def main(out_path: str) -> None`. Output JSON closed keys: `{"cpu": str, "n_points": 500000, "n_elements": int, "runs": 3, "unstructured": {"build_s": float, "query_s": float}, "tetmesh_query_s": float}`; every time is the median of 3 runs (`time.perf_counter`).
    Build time: `loop_common.supports.UnStructuredTetMesh(nodes, elements, neighbours)` (see `_3d_unstructured_tetra.py:37`) for the elements and nodes of a `TetMesh` split grid with cells `[63, 63, 50]` (992 250 elements), origin 0, step 1. `build_s` is the constructor time (it builds the table).
    Query time: `evaluate_shape` of `UnStructuredTetMesh` for 500 000 points from `default_rng(14)` uniform in the box of the mesh built from the nodes of `packages/loop_common/tests/{nodes,elements,neighbours}.txt` (the stand-in fixture of T003, same files). `n_elements` is the count of that mesh.
    `tetmesh_query_s`: `TetMesh.get_element_for_location` for the same count of points on the split grid. The `cpu` string comes from `/proc/cpuinfo` `model name`, else `platform.processor()`.

## Phase 2: Foundation, stage S1 (core mesh, P1)

- [x] T005 [Found] [M] Make the module skeleton: types, `MeshError`, stubs, re-exports, dev dependency (D1, D2).
  - Files: `packages/loop_common_core/src/lib.rs`, `packages/loop_common_core/src/mesh/mod.rs`, `packages/loop_common_core/src/mesh/error.rs`, `packages/loop_common_core/src/mesh/tetra.rs`, `packages/loop_common_core/src/mesh/p2.rs`, `packages/loop_common_core/src/mesh/lookup.rs`, `packages/loop_common_core/src/mesh/quality.rs`, `packages/loop_common_core/src/mesh/split.rs`, `packages/loop_common_core/src/mesh/tetgen.rs`, `packages/loop_common_core/Cargo.toml`, `packages/loop_common_core/tests/common/mod.rs`, `packages/loop_model_core/tests/fold_build.rs`, `packages/loop_model_core/tests/mesh_eval.rs`, `packages/loop_model_core_py/src/lib.rs`, `packages/loop_model_core/src/mesh/field.rs`, `packages/loop_model_core/src/mesh/mod.rs`, `packages/loop_model_core/src/model/build.rs`, `packages/loop_model_core/src/model/mesh_rows.rs`, `packages/loop_model_core/src/model/mesh_extra.rs`, `packages/loop_model_core/src/model/mod.rs`
  - Needs: T001
  - Wave: 2
  - Done when: `cargo check -p loop-common-core --all-targets` and `cargo check -p loop-common-core --all-targets --features parallel` pass.
  - Context: Replace the 013 module. Remove `Search`, the field `search` and `Option<Faces>`. All public items are in plan `D1` (types, constants `NO_NEIGHBOUR = u32::MAX`, `NO_ELEMENT = u32::MAX`, `BARY_TOL = 1e-9`; enums `Order {P1,P2}`, `Orientation {Any,Positive}`; structs `Location { element: usize, bary: [f64;4] }`, `Located { element: Vec<u32>, bary: Vec<[f64;4]> }`, `Faces { pairs: Vec<[u32;2]>, nodes: Vec<[u32;3]>, normals: Vec<[f64;3]> }`, `Obb { origin, axes: [[f64;3];3], extent }`) and `D2` (`MeshError` with the 11 variants of the plan, `Display` text names the element, node, file or line, `impl std::error::Error`).
    `TetraSupport` private-to-the-module fields (`pub(super)`): `order: Order, nodes: Vec<[f64;3]>, elements: Vec<u32>, neighbours: Vec<u32>, faces: Faces, frame: Option<RigidTransform>, inv: Vec<[f64;9]>, lookup: lookup::Lookup, digest: u64`.
    Every method of D1 exists as a stub with its exact signature: `todo!()` body, EXCEPT `lookup::Lookup::build(..)` which returns an empty table (so that `new` works in T007). Free functions in stubs: `p2::add_edge_nodes`, `quality::element_quality`, `tetgen::read_tetgen`, `read_tetgen_paths`, `TetgenSource`, `split::split_grid`.
    `lib.rs` re-exports `mesh::{MeshError, TetraSupport, Order, Orientation, Location, Located, Faces, Obb, QualityReport, ElementQuality, NO_NEIGHBOUR, NO_ELEMENT, BARY_TOL, read_tetgen, read_tetgen_paths, TetgenSource}`. `Cargo.toml`: dev-dependency `serde_json = "1"`.
    **Answer (user, T001 stop): widen T005.** T001 found that `Search` and the public struct fields are used outside the mesh module: `packages/loop_model_core/tests/fold_build.rs` (struct literal, line 71), `packages/loop_model_core/tests/mesh_eval.rs` (lines 61, 205), `packages/loop_model_core_py/src/lib.rs` (lines 29, 1273, 1316-1365: struct literal, `support.search = ...`, `support.faces = ...`, and `digest()` that hashes `s.search`). Because T005 makes the fields `pub(super)` and removes `Search`, change these three files so that they compile: build each mesh with `TetraSupport::new(order, nodes, elements, None, Orientation::Any, frame)` (use `.expect(..)` in tests; map the `MeshError` to the existing error type in the Python crate); drop every use of `Search`, `search` and `faces: None`; in the Python crate, still read the `search` and `faces` keys of the recipe but ignore their values (keep the key check, so old recipes load); `digest` uses `support.digest()`. Do not change other behaviour. `cargo check --workspace --all-targets` must pass. These model-core tests may panic at run time (`todo!`) until T007 and T017; this is expected, do not run them in T005.
    **Answer 2 (user, T005 stop): option 2.** `packages/loop_model_core/src` also uses the removed 013 API (`support.frame`, `support.shape(e, q)`, `shape_derivatives`, `support.faces` as Option, `Faces.quadrature`, `p2::shape_d2`). The plan drops the face quadrature and the second derivative (OP8: spec 015 puts them in `loop_interpolation_core`). Do NOT add them to `TetraSupport`. Make a new local module `packages/loop_model_core/src/model/mesh_extra.rs` that holds the face quadrature (type and the value that the recipe carries) and a `shape_d2` function that uses only the new public accessors (`order()`, `nodes()`, `element()`, `faces()`, `bary_gradients()`). Move `loop_model_core/src` to the new accessors (`order()`, `frame()`, `faces()`, `nodes()`, `shape(bary)`, `shape_gradients(e, bary)`; for a world point use `locate`/barycentric coordinates as needed). Keep the recipe behaviour: the Python crate still parses `faces.quadrature` from the recipe and passes it to model-core through the local module. The files listed above may be edited; keep the changes minimal. Spec 015 later moves `mesh_extra.rs` to `loop_interpolation_core`.
    `tests/common/mod.rs`: `pub struct Rng(u64)` (xorshift64*, `next_f64() -> f64` in [0,1)), `pub fn rotate_xy(p: [f64;3], deg: f64) -> [f64;3]` (rotation about x then about y by `deg`), `pub fn load_reference() -> serde_json::Value` (reads `tests/data/split_reference.json` via `env!("CARGO_MANIFEST_DIR")`), `pub fn fixture_text(name: &str) -> String` (reads `tests/data/tetgen/<name>`).
  Answer 3 (user, after the PR 12 parity failures, 2026-12-07): model-core keeps the
  Python element choice. The common mesh keeps C-006. loop_model_core reads the recipe
  keys `search` (module `mesh/search.rs`) and `faces` (`RecipeFaces` in
  `model/mesh_extra.rs`) again. This replaces the T005 migration to the common lookup
  and faces. The spec and plan do not say this yet.

- [x] T006 [P] [US2] [M] Test: construction, checks, neighbours, faces for P1 (FR-001, FR-005, FR-008; story 2 scenarios 2 to 4).
  - Files: `packages/loop_common_core/tests/mesh_core.rs`
  - Needs: T005
  - Wave: 3
  - Done when: `cargo test -p loop-common-core --release --test mesh_core` fails first (stub `todo!`), then passes after T007.
  - Context: Build small meshes by hand with `TetraSupport::new(Order::P1, nodes, elements, neighbours, Orientation::Positive, None)`. Cases: two tetrahedra sharing a face (valid: `neighbours(0)[i] == 1` where `i` is the local slot of the node that element 1 does not share; `faces().pairs == [[1,0]]`; `faces().nodes` = the 3 shared nodes ascending; normal = `cross(n1-n0, n2-n0)`); an element with a negative volume gives `MeshError::InvertedElement { element: 1, .. }` with `Positive` and is accepted with `Any`; 4 coplanar nodes give `EmptyElement`; a node that no element uses gives `UnusedNode { node }`; node index 99 gives `NodeIndexOutOfRange`; a NaN coordinate gives `NonFiniteNode`; `elements.len() = 5` gives `BadElementLength`; a given neighbours table with one wrong entry gives `NeighboursMismatch { element, slot }`; a correct table passes; `None` makes the same table; 3 elements on one face give `NonManifoldFace`. Check that `to_string()` of each error contains the element or node number. Also: `fn assert_send_sync<T: Send + Sync>()` called with `TetraSupport`; `digest()` differs when one node coordinate changes; `volume(e)` and `barycentre(e)` of the unit tetrahedron `(0,0,0),(1,0,0),(0,1,0),(0,0,1)` are `1/6` and `(0.25,0.25,0.25)`.

- [x] T007 [Found] [M] Implement `TetraSupport::new` for P1: checks, neighbours, faces, inverse matrices, digest, accessors (D3, D4, D6 P1 part).
  - Files: `packages/loop_common_core/src/mesh/tetra.rs`
  - Needs: T006
  - Wave: 4
  - Done when: `cargo test -p loop-common-core --release --test mesh_core` passes.
  - Context: Follow plan D3 (steps 1 to 6 in that order; first error stops), D4 (`build_neighbours` by sorting `(face, e, i)`; `build_faces` in the order of Python: `e` ascending, then neighbour `n < e` ascending) and D6 (`inv = E^-1` with `E = [v1-v0, v2-v0, v3-v0]` as columns, stored row-major `[f64;9]`; `bary[1..4] = inv * (p - v0)`; `bary[0] = 1 - sum`; `bary_gradients`: `g_i` = row `i-1` of `inv`, `g_0 = -(g_1+g_2+g_3)`).
    Signed volume `V = det[v1-v0, v2-v0, v3-v0] / 6`. Empty element: `|det| <= 1e-14 * L^3` (`L` = longest corner edge) or not finite. `Positive` rejects `V <= 0`.
    `new` calls `lookup::Lookup::build(...)` at step 6 (a stub that returns an empty table until T017). `digest`: FNV-1a 64 over the little-endian bytes of every node coordinate, then every element index.
    Implement `new`, `order`, `width`, `n_nodes`, `n_elements`, `nodes`, `element`, `neighbours`, `faces`, `frame`, `digest`, `volume` (`|V|`), `barycentre`, `bary_gradients`, and `shape` and `shape_gradients` for P1 only (for `Order::P2` call `p2::shape(bary)` and `p2::shape_gradients(&self, e, bary)`, still stubs). Do not touch the other files. The mesh module must not panic for bad data.

- [x] T008 [P] [US1] [M] Test: shape functions and gradients for P1 and P2 against the Python reference (FR-006, FR-012, SC-008).
  - Files: `packages/loop_common_core/tests/mesh_shape.rs`
  - Needs: T002, T005
  - Wave: 3
  - Done when: `cargo test -p loop-common-core --release --test mesh_shape` fails first, then passes after T011 (the mesh comes from `from_grid`; the P1 and P2 shape code is in T007 and T009).
  - Context: Mesh: `TetraSupport::from_grid(&StructuredGrid3D { origin: [10.0,-3.0,2.0], nsteps: [7,5,4], step_vector: [0.5,2.0,1.5] }, Order::P1 or P2, None)` (grid `aniso`). Read `tests/data/shape_p1.bin` and `shape_p2.bin` with `f64::from_le_bytes` (layout: first 8 bytes = kept count `n`; then `n` records of `3 + 4 + 1 + 10 + 30` float64: `x y z`, `bary[4]`, element index, `N[10]`, `dN[10 x 3]` row-major).
    For each record: `locate(p)` gives the same element index and `bary` to `1e-9`; `shape(bary)` equals `N` and `shape_gradients(e, bary)` equals `dN`; tolerances (OP9): values absolute `1e-10`, gradients absolute `1e-8`. Also: the sum of the shape values is 1 (1e-12); for nodal values `a . x + c` the interpolated value `sum N_i f_i` and gradient `sum dN_i f_i` are exact (1e-9) at 100 random points, for P1 and P2 (P2 node coordinates from `nodes()`).

- [x] T009 [Found] [M] Implement P2: edge nodes, `new_p2_from_p1`, P2 shape functions and gradients (D6, D7; OP5, OP6).
  - Files: `packages/loop_common_core/src/mesh/p2.rs`, `packages/loop_common_core/src/mesh/tetra.rs`
  - Needs: T007, T008
  - Wave: 5
  - Done when: `cargo test -p loop-common-core --release --test mesh_core --test mesh_shape` passes for the P2 cases that do not need the split grid (the rest passes after T011); `cargo clippy -p loop-common-core --all-targets -- -D warnings` passes.
  - Context: **Orchestrator note (T007 report):** T005 made no `p2::shape` or `p2::shape_gradients` stubs. Add them as `pub(super)` here, and replace the two `todo!()` `Order::P2` arms in `tetra.rs` (`TetraSupport::shape` and `shape_gradients`) with calls to them; rename `_bary` to `bary` in `shape_gradients`. Change nothing else in `tetra.rs`.
    `pub enum EdgeNumbering { FirstUse, Sorted }`; `pub fn add_edge_nodes(nodes: &[[f64;3]], p1: &[u32], numbering: EdgeNumbering) -> (Vec<[f64;3]>, Vec<u32>)`: returns nodes plus midpoints (`0.5 * (a + b)`) and 10-node elements. Local positions 4 to 9 hold the edges (2,3), (0,3), (0,1), (1,2), (1,3), (0,2) of the 4 corners. `FirstUse`: loop elements in order, edges in the order (0,1),(0,2),(0,3),(1,2),(1,3),(2,3), key = sorted node pair, new key gets `n_nodes + count`. `Sorted`: unique sorted pairs in lexicographic order; rank `r` gets `n_nodes + r`.
    `impl TetraSupport { pub fn new_p2_from_p1(nodes, elements, neighbours, orientation, frame) -> Result<TetraSupport, MeshError> }`: check the 4-node elements with `TetraSupport::new(Order::P1, ..)` first (so errors name the P1 element), then `add_edge_nodes(.., Sorted)`, then `TetraSupport::new(Order::P2, ..)` with the same `neighbours` and `orientation`.
    `pub(super) fn shape(bary: [f64;4]) -> [f64;10]`: `N_i = (2 b_i - 1) b_i` for i < 4; `N4 = 4 b3 b2`, `N5 = 4 b0 b3`, `N6 = 4 b0 b1`, `N7 = 4 b1 b2`, `N8 = 4 b1 b3`, `N9 = 4 b0 b2`.
    `pub(super) fn shape_gradients(s: &TetraSupport, e: usize, bary: [f64;4]) -> [[f64;3];10]` with `g = s.bary_gradients(e)`: i < 4: `(4 b_i - 1) g_i`; N4: `4 (b3 g2 + b2 g3)`; N5: `4 (b0 g3 + b3 g0)`; N6: `4 (b0 g1 + b1 g0)`; N7: `4 (b1 g2 + b2 g1)`; N8: `4 (b1 g3 + b3 g1)`; N9: `4 (b0 g2 + b2 g0)`.

## Phase 3: Story 3, the split-grid mesh (priority P2) and story 2, TetGen files

- [x] T010 [P] [US3] [M] Test: the split-grid mesh equals the Python mesh (FR-010, SC-005; story 3).
  - Files: `packages/loop_common_core/tests/mesh_split.rs`
  - Needs: T002, T005
  - Wave: 3
  - Done when: `cargo test -p loop-common-core --release --test mesh_split` fails first (stub `todo!`), then passes after T011.
  - Context: Read `common::load_reference()` (T002 JSON: `grids[]` with `name`, `origin`, `nsteps`, `step_vector`, `p1` and `p2` blocks). For each of the 5 grids and for `Order::P1` and `Order::P2`: `TetraSupport::from_grid(&StructuredGrid3D { origin, nsteps, step_vector }, order, None)`.
    **Answer (user, T011 stop): option 1.** Python gives the node order inside a face by an unstable numpy tie-break, so it is not a rule. For P1, compare `faces().nodes` with the reference as SETS (sort each triple of both sides), and compare `faces().normals` UP TO SIGN: `|n_ours - n_ref| <= 1e-12 * max(1, |n_ref|)` OR `|n_ours + n_ref| <= ...` for each component set (test the whole vector, not each component). `pairs` stay exact. Our order stays ascending (plan D4, T006). Also: `mesh_shape` (T008) needs `locate`, so it passes after T017, not after T011 (the `Done when` of T008 and T011 name T011; T017 closes it).
    Checks: node count equal and each coordinate relative difference `<= 1e-12` (use `|a-b| <= 1e-12 * max(1, |b|)`); `element(e)` equals the reference row for every `e` (exact); P1 only: each `neighbours(e)` row, with `NO_NEIGHBOUR` for `-1`, sorted, equals the sorted reference row (OP4: the column order differs from Python); `faces().pairs`, `faces().nodes` equal the reference exactly; `faces().normals` relative `1e-12`. Also: `from_grid` with `nsteps = [1,3,3]` gives `MeshError::BadGrid`; a step of 0 gives `BadGrid`; the `thin` grid (step z 0.001) builds. Also `quality()` of the `unit` grid returns a report with `elements.len() == n_elements` (the numbers are recorded by T021).

- [x] T011 [US3] [M] Implement the split grid and `from_grid` (D9).
  - Files: `packages/loop_common_core/src/mesh/split.rs`
  - Needs: T010, T009
  - Wave: 6
  - Done when: `cargo test -p loop-common-core --release --test mesh_split --test mesh_shape` passes.
  - Context: `pub(super) fn split_grid(grid: &StructuredGrid3D, order: Order) -> Result<(Vec<[f64;3]>, Vec<u32>), MeshError>` and `impl TetraSupport { pub fn from_grid(grid, order, frame) -> Result<TetraSupport, MeshError> }` which calls `split_grid` then `TetraSupport::new(order, nodes, elements, None, Orientation::Any, frame)`.
    `grid.nsteps` counts NODES; each must be `>= 2` and each step `> 0` (finite), else `MeshError::BadGrid { reason }`. Node `i + nx * (j + ny * k)` = `origin + step_vector * (i, j, k)`. Cells: `i` fastest, then `j`, then `k`; cell count `(nx-1)(ny-1)(nz-1)`. Corner `c` of cell `(i,j,k)`: `(i + dx[c]) + nx * ((j + dy[c]) + ny * (k + dz[c]))` with `dx = [0,1,0,1,0,1,0,1]`, `dy = [0,0,1,1,0,0,1,1]`, `dz = [0,0,0,0,1,1,1,1]`.
    Cell is even when `i + j + k` is even. Even masks: `[[7,1,2,4],[6,2,4,7],[5,1,4,7],[0,1,2,4],[3,1,2,7]]`; odd masks: `[[0,6,5,3],[7,3,5,6],[4,0,5,6],[2,0,3,6],[1,0,3,5]]`. Element `5 * cell + m` is `[corner[mask[m][0]], .., corner[mask[m][3]]]`. `Order::P2`: `p2::add_edge_nodes(&nodes, &elements, EdgeNumbering::FirstUse)`.

- [x] T012 [P] [US2] [M] Test: the TetGen reader (FR-007, FR-008; story 2).
  - Files: `packages/loop_common_core/tests/mesh_tetgen.rs`
  - Needs: T003, T005
  - Wave: 3
  - Done when: `cargo test -p loop-common-core --release --test mesh_tetgen` fails first (stub `todo!`), then passes after T013.
  - Context: API: `read_tetgen(nodes: TetgenSource, elements: TetgenSource, neighbours: Option<TetgenSource>, order: Order, frame: Option<RigidTransform>)`, `TetgenSource { name: &str, text: &str }`, `read_tetgen_paths(&Path, &Path, Option<&Path>, Order, Option<RigidTransform>)`. Fixture: `common::fixture_text("box.node")`, `"box.ele"`, `"box.neigh"` (752 nodes, 2582 elements, 0-based).
    Cases: (1) fixture with neighbours reads; `n_nodes() == 752`, `n_elements() == 2582`; (2) without neighbours gives equal `neighbours(e)` for all `e`; (3) one changed number in `.neigh` gives `NeighboursMismatch`; (4) `.ele` cut after 100 lines gives `Read { file: "box.ele", line, .. }` and `to_string()` has the file name and a line number; (5) a header count that is too large gives `Read`; (6) an element node index 752 gives `NodeIndexOutOfRange`; (7) a node that no element uses (append a node line and raise the header count) gives `UnusedNode`; (8) 1-based files (add 1 to all indices in the text of `.node`, `.ele`, `.neigh` except `-1`) give the same mesh as 0-based; (9) comment lines (`# text`) and blank lines are skipped and counted in line numbers; (10) `.ele` header `2582 10 0` gives `UnsupportedNodeCount { found: 10 }`; (11) `Order::P2` gives `n_nodes() > 752` and `width() == 10`; (12) an element with negative signed volume (swap two nodes of one element of a small hand-made set) gives `InvertedElement`; (13) `read_tetgen_paths` with a missing file gives `Read { line: 0, .. }`; (14) a NaN or `abc` coordinate gives `Read`. Use `std::env::temp_dir()` plus a unique folder name for path tests.

- [x] T013 [US2] [M] Implement the TetGen reader (D8; OP3, OP6).
  - Files: `packages/loop_common_core/src/mesh/tetgen.rs`
  - Needs: T012, T009
  - Wave: 6
  - Done when: `cargo test -p loop-common-core --release --test mesh_tetgen` passes.
  - Context: Plan D8 is the rule. Lines that are empty or start with `#` (after trim) are skipped; text after `#` is cut; line numbers count all lines from 1. `.node`: header `<n> <dim> <n_attr> <marker>` (`dim` must be 3), then `n` lines `<index> x y z ...`; the first index is the base (0 or 1) and later indices must be `base + k`. `.ele`: header `<n> <nodes_per_tet> <n_attr>`; only 4 is accepted (10 gives `UnsupportedNodeCount { found: 10 }`); node values minus the node base. `.neigh`: header `<n> 4`; `n` must equal the element count; `-1` = border; other values minus the ELEMENT base (first index of `.ele`) and converted to `NO_NEIGHBOUR` for `-1`.
    Any short line, bad number, bad count or early end: `MeshError::Read { file: name.to_string(), line, message }`. Node coordinates that are not finite: `Read` too.
    Constant `const TETGEN_SIGN: f64 = 1.0;` multiplies the signed volume rule: if the fixture set has all `V < 0` with `V = det[v1-v0, v2-v0, v3-v0]/6`, the reader must still pass the fixture. Check this with the fixture first: if the fixture has `V < 0`, set `TETGEN_SIGN = -1.0` and swap corner order 0 and 1 of every element in the reader (so that the mesh has `V > 0`), and write a comment that says so. If the fixture mixes signs, stop and report (OP3).
    `Order::P1`: `TetraSupport::new(P1, .., Orientation::Positive, frame)`; `Order::P2`: `TetraSupport::new_p2_from_p1(.., Orientation::Positive, frame)`. `read_tetgen_paths`: `std::fs::read_to_string`; the path text is `name`; an io error gives `Read { file, line: 0, message }`.

## Phase 4: Story 1, the lookup (priority P1)

- [x] T014 [P] [US1] [M] Test: the lookup agrees with the brute-force check (FR-002, FR-003; SC-004; edge cases).
  - Files: `packages/loop_common_core/tests/mesh_lookup.rs`
  - Needs: T011, T013
  - Wave: 7
  - Done when: `cargo test -p loop-common-core --release --test mesh_lookup` fails first (the stub `locate` is `todo!`), then passes after T017.
  - Context: API: `locate(p) -> Option<Location>`, `locate_batch(&[f64]) -> Located` (`NO_ELEMENT`, bary NaN outside), `locate_brute_force(p)`. Same predicate: first element (lowest index) with `min(bary) >= -BARY_TOL`.
    Ten meshes: five base meshes (`from_grid` P1 for `unit` and `thin` of T002 and for a grid `[21,21,21]` step 1; `read_tetgen` of the fixture; `from_grid` P2 `aniso`), each in two forms: not turned, and turned (every node mapped with `common::rotate_xy(p, 45.0)` before `TetraSupport::new(.., None frame)`; for a grid mesh, take `nodes()` and `elements` of the unturned mesh, so rebuild with `new`). Points: 1 000 000 per mesh (100 000 if `cfg!(debug_assertions)`) from `common::Rng` with a fixed seed, uniform in the OBB-free bounding box of the nodes enlarged by 10 % (so some points are outside).
    Checks: for every point, `locate_batch` equals `locate_brute_force` (element equal, bary equal to 1e-12, `None` equal to `NO_ELEMENT`); every inside point has `bary` in `[-1e-9, 1 + 1e-9]`; a point outside has no element (not the near element).
    Also: points on a shared face, an edge, a node (use `nodes()` and the face nodes of `faces()`): the element is the lowest index among those that hold the point (compare with brute force and with an explicit loop); non-finite points (NaN, inf) give `None` with no panic; a mesh with a hole (remove the elements of one cell of a `[5,5,5]` grid, keep nodes used by others; use `new` with the rest) gives `None` for a point in the hole; the `thin` grid (thickness 1e-3 of the length) agrees; an element of volume 1e-13 of the mesh volume (hand-made: a tiny tetrahedron filling the corner of a larger set) is found at its barycentre.

- [x] T015 [P] [US1] [M] Test: a rigid transform of the mesh gives the same lookup (FR-013, SC-010).
  - Files: `packages/loop_common_core/tests/mesh_frame.rs`
  - Needs: T011, T013
  - Wave: 7
  - Done when: `cargo test -p loop-common-core --release --test mesh_frame` fails first, then passes after T017.
  - Context: `RigidTransform::new(origin, rotation)` (`to_local`: `R (p - origin)`; `to_world`: `Rᵀ q + origin`). Take the fixture mesh and a split grid `aniso`. Mesh A: nodes as they are, `frame = Some(T)` (nodes are in the local frame; the world point is `T.to_world(q)`). Mesh B: every node moved to world with `T.to_world`, `frame = None`. For 10 000 random points inside the box (world coordinates made with `T.to_world` of random local points): `locate` of A and B give the same element, and `bary` equal to `1e-9`. A point outside gives `None` for both. Use `T` = rotation of 30 degrees about z then 20 about x, origin `[5.0, -2.0, 7.0]`. `bary_gradients` of A and B differ by `T` only: `vector_to_world(gradA) == gradB` to `1e-9`.

- [x] T016 [P] [US1] [M] Test: the same result for each thread count (FR-004, SC-009).
  - Files: `packages/loop_common_core/tests/mesh_parallel.rs`
  - Needs: T011, T013
  - Wave: 7
  - Done when: `cargo test -p loop-common-core --release --features parallel --test mesh_parallel` fails first, then passes after T017.
  - Context: The whole file is under `#![cfg(feature = "parallel")]`. Mesh: `from_grid` P1 with nodes `[41,41,41]` and the fixture (turned by 45 degrees as in `mesh_lookup`). 1 000 000 random points (100 000 in debug). Run `locate_batch` inside `rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap().install(|| mesh.locate_batch(&points))` for `n = 1` and `n = 8`. `Located` of the two runs must be equal bit for bit: compare `element` and the `to_bits()` of each `bary` value (NaN included). Also compare with a run without a pool (default global pool).

- [x] T017 [US1] [M] Implement the oriented box, the lookup table and the queries (D5; OP10).
  - Files: `packages/loop_common_core/src/mesh/lookup.rs`, `packages/loop_common_core/src/mesh/tetra.rs`
  - Needs: T014, T015, T016
  - Wave: 8
  - Done when: `cargo test -p loop-common-core --release --test mesh_lookup --test mesh_frame` passes, and `cargo test -p loop-common-core --release --features parallel --test mesh_parallel --test mesh_lookup` passes.
  - Context: **Orchestrator note (wave 8):** T005 put the stubs of `obb`, `locate`, `locate_batch` and `locate_brute_force` in `tetra.rs` (about lines 209-226). Remove them there and implement them in `lookup.rs` (`impl TetraSupport`), as the text below says; change nothing else in `tetra.rs`. Also: `mesh_shape` (T008) passes only now, so its tests are part of the check (`--test mesh_shape`). The review of wave 7 added tests that check a box padding larger than `BARY_TOL` (`point_just_outside_a_boundary_face_is_inside_by_tolerance`): `pad = 1e-8 * Lmax` as below satisfies it.
    Plan D5 is the rule. `pub(super) struct Lookup { obb: Obb, nc: [usize;3], inv_h: [f64;3], pad: f64, starts: Vec<u32>, items: Vec<u32> }`; `Lookup::build(nodes, elements, width, neighbours, n_elements)` replaces the empty stub of T005 and is called by `TetraSupport::new` (step 6 of D3); keep that call signature as T005 wrote it.
    OBB: try (1) world axes, (2) principal axes (cyclic Jacobi on the covariance of the corner nodes, at most 50 sweeps, stop when the off-diagonal norm is below `1e-14` of the diagonal norm, rows sorted by eigenvalue largest first, sign so the largest component is positive), (3) face axes (largest border face normal; second axis = largest border face with `|n . a1| < 0.9`, made orthogonal and normalised; third = cross; skip if none). The smallest box volume wins; a tie goes to the earlier candidate. Box = min and max of the corner nodes on the axes (`q = axes * (p - origin)`).
    Table: `pad = 1e-8 * Lmax` (longest corner edge). `h = cbrt(V_box / n_elements)`; `nc[d] = clamp(ceil(extent[d]/h), 1, 2048)`; while `nc[0]*nc[1]*nc[2] > max(64, 4*n_elements)` do `h *= 1.26` and recompute; `inv_h[d] = nc[d]/extent[d]` (`extent[d] == 0`: `nc[d] = 1`, `inv_h[d] = 0`). Element cell range from its 4 corners' box coordinates minus and plus `pad`, `floor(x * inv_h)` clamped to `0..nc-1`. Two passes in element order (items of a cell ascend by element index). One thread.
    `new` accepts an empty mesh (0 elements; review of T007): `Lookup::build` and the queries must not panic for it (give an empty table; `locate` gives `None`).
    Methods (in `impl TetraSupport`, this file): `obb()`, `locate(p_world)`, `locate_batch`, `locate_brute_force`. Query: non-finite `p` gives `None`; `frame.to_local` once; box coordinates; outside `[-pad, extent + pad]` gives `None`; cell; first element with `min(bary) >= -BARY_TOL` wins. `locate_batch`: `fill(points, element, bary)`; with `#[cfg(feature = "parallel")]` use `par_chunks(3 * 4096)` over points and `par_chunks_mut(4096)` over the outputs; else a loop. A length that is not a multiple of 3 panics with a clear message.

## Phase 5: Quality, measurement and finish

- [x] T018 [P] [US2] [M] Test: element quality and the quality report (FR-009; SC-003; story 3 scenario 2).
  - Files: `packages/loop_common_core/tests/mesh_quality.rs`
  - Needs: T011, T013
  - Wave: 7
  - Done when: `cargo test -p loop-common-core --release --test mesh_quality` fails first (stub), then passes after T019.
  - Context: `element_quality(corners: [[f64;3];4]) -> ElementQuality { min_dihedral_deg, radius_ratio }`; `TetraSupport::quality() -> QualityReport { elements, min_dihedral_deg, mean_min_dihedral_deg, min_radius_ratio, mean_radius_ratio }`.
    Values: a regular tetrahedron `(1,1,1),(1,-1,-1),(-1,1,-1),(-1,-1,1)` gives `min_dihedral_deg = acos(1/3) in degrees = 70.52877937` (1e-6) and `radius_ratio = 1.0` (1e-12). A sliver (4 corners almost in one plane, height 1e-4) gives `min_dihedral_deg < 1` or a `radius_ratio < 0.01`. The report is the same for a P1 and a P2 mesh of the same corners. The mesh minimum is the minimum over the elements; the means are arithmetic means.
    Mesh checks: `from_grid` `unit` (P1) has `elements.len() == 320`; print (with `eprintln!`) the four numbers of the report for the `unit` and `aniso` grids and for the fixture, so that T021 can copy them. Fixture check: assert `min_radius_ratio > 0.0` and `min_dihedral_deg > 0.0` only. The numbers of SC-003 (15 degrees, 0.7) are NOT asserted here (OP2: the stand-in is not evidence).

- [x] T019 [US2] [M] Implement the quality functions (D10).
  - Files: `packages/loop_common_core/src/mesh/quality.rs`
  - Needs: T018
  - Wave: 8
  - Done when: `cargo test -p loop-common-core --release --test mesh_quality --test mesh_split` passes.
  - Context: Plan D10. `pub struct ElementQuality { pub min_dihedral_deg: f64, pub radius_ratio: f64 }`, `pub struct QualityReport { pub elements: Vec<ElementQuality>, pub min_dihedral_deg: f64, pub mean_min_dihedral_deg: f64, pub min_radius_ratio: f64, pub mean_radius_ratio: f64 }` (derive `Debug, Clone, PartialEq` and `Copy` for the first); these types were declared by T005 in `mod.rs` or this file: keep their place. `pub fn element_quality(corners: [[f64;3];4]) -> ElementQuality`; `impl TetraSupport { pub fn quality(&self) -> QualityReport }`.
    Dihedral at the edge between the faces opposite corners `i` and `j`: `acos(-n_i . n_j)` (clamp the argument to [-1,1]) with `n_i`, `n_j` the OUTWARD unit normals; minimum of the 6 edges, in degrees. Outward normal of face `i`: cross product of two edges of the face, flipped if it points to the corner `i`.
    Radius ratio `3 * r_in / R`: `r_in = 3 |V| / (sum of the 4 face areas)`; circumsphere centre `c` solves `2 (v_i - v0) . (c - v0) = |v_i - v0|^2` for `i = 1..3` (3 x 3 solve by Cramer's rule); `R = |c - v0|`. A degenerate element (det 0) gives `radius_ratio = 0.0` and `min_dihedral_deg = 0.0`, no panic. P2: use the first 4 nodes of each element. Empty mesh: all numbers 0.0.

- [x] T020 [P] [US1] [M] Write the timing example for the lookup (SC-001, SC-002, SC-007).
  - Files: `packages/loop_common_core/examples/lookup_timing.rs`
  - Needs: T017, T004
  - Wave: 9
  - Done when: `cargo run -p loop-common-core --release --features parallel --example lookup_timing` prints one JSON line with the four keys below.
  - Context: Print `{"build_s": f64, "query_s_1thread": f64, "query_s_all_threads": f64, "query_s_turned": f64, "n_elements": usize, "n_points": 500000}`; each time is the median of 3 runs (`std::time::Instant`).
    Build: `TetraSupport::from_grid` with nodes `[64, 64, 51]` (cells `[63, 63, 50]`, 992 250 elements), origin 0, step 1; `build_s` is the time of `from_grid` (it includes the table build; one thread). Query: 500 000 points from a small xorshift64* generator (seed 14) uniform in the box. `query_s_1thread`: inside `rayon::ThreadPoolBuilder::new().num_threads(1)`; `query_s_all_threads`: global pool. `query_s_turned`: the same mesh with every node rotated by 45 degrees about x and then about y (rebuilt with `TetraSupport::new(.., Orientation::Any, None)`), points turned the same way, all threads.
    The example needs the feature `parallel`; without it, use a plain loop for all three and print the same keys. Mark the example with `required-features = ["parallel"]` only if `Cargo.toml` already has an `[[example]]` table for it; do not edit `Cargo.toml` (it is not in `Files`).

- [x] T021 [Finish] [M] Run the timing and write the measurements (SC-001, SC-002, SC-003, SC-007; C-007).
  - Files: `specs/014-native-tetmesh/measurements.md`
  - Needs: T020, T019, T004
  - Wave: 10
  - Done when: `measurements.md` has the sections "Start", "Baseline", "Rust", "Ratios", "Quality", "Decision on the targets"; each of SC-001, SC-002, SC-003, SC-007 has a line with the number, the target and pass, fail or unconfirmed.
  - Context: Read `specs/014-native-tetmesh/baseline.json` (T004) and run the example of T020 on the same computer. Ratios: SC-001 = `query_s_all_threads / unstructured.query_s` (target <= 0.05); SC-002 = `query_s_turned / query_s_all_threads` (target <= 1.2); SC-007 = `build_s` for 1 000 000 elements (target <= 2 s; the mesh has 992 250 elements, scale by 1 000 000 / 992 250 if needed). Quality: copy the `eprintln!` numbers of `cargo test -p loop-common-core --release --test mesh_quality -- --nocapture` for `unit`, `aniso` and the fixture. SC-003: the fixture is a STAND-IN (OP2); write `unconfirmed (stand-in fixture)` and the measured numbers; also write the split-grid numbers, which tell whether the maintainer's guess about poor conditioning is right (C-004).
    If a target is missed, do NOT change the code in this task. Write the numbers, the likely cause (build or query: SC-007 note of the spec) and a proposal for the change of `h` or the caps of D5 (OP10), and mark the line `fail`. A changed target needs the reason in "Decision on the targets" (C-007).

- [x] T022 [Finish] [S] Document the mesh in the crate README and `ROADMAP.md`.
  - Files: `packages/loop_common_core/README.md`, `ROADMAP.md`
  - Needs: T021
  - Wave: 11
  - Done when: `grep -c "Tetrahedral mesh" packages/loop_common_core/README.md` prints 1 or more, and `grep -c "014-native-tetmesh" ROADMAP.md` prints 1 or more.
  - Context: README: add a section "Tetrahedral mesh" (max 25 lines) with: the three ways to make a mesh (`TetraSupport::new`, `read_tetgen` / `read_tetgen_paths`, `from_grid`), the lookup (oriented box and table, lowest index on a shared face, edge or node), `locate_batch` (world coordinates, `3n` values, parallel with the feature `parallel`), the shape functions (P2 node order: 4 corners, then edges (2,3), (0,3), (0,1), (1,2), (1,3), (0,2)), `quality()`. State that TetGen is not a dependency and that kiridashi is not used.
    ROADMAP: add one line under the stage list that names `specs/014-native-tetmesh` (native tetrahedral mesh in the common crate, with the oriented-box lookup) and its state "built". Do not change other lines.

- [x] T023 [Finish] [M] Run the full gate of the project and fix what fails.
  - Files: `packages/loop_common_core/`
  - Needs: T022
  - Wave: 12
  - Done when: `cargo fmt -p loop-common-core --check`, `cargo clippy -p loop-common-core --all-targets --features parallel -- -D warnings`, `cargo test -p loop-common-core --release` and `cargo test -p loop-common-core --release --features parallel` pass, `cargo build -p loop-common-core --release --target wasm32-unknown-unknown` passes, `cargo tree -p loop-common-core` lists none of `pyo3`, `numpy`, `wasm-bindgen`, and `ruff check LoopStructural packages && pytest` passes.
  - Context: Fix only what this spec added (files under `packages/loop_common_core/src/mesh/`, its tests, tools and example). If a failure comes from another spec, stop and report. No test tolerance may be changed to pass; a changed tolerance needs the reason in `measurements.md` (and a stop for the maintainer if it is a tolerance of spec 008). Run `git grep -n -w Search -- '*.rs'` and report any use of the removed type.

## Wave table

| Wave | Tasks | Tier [S] | Tier [M] |
|---|---|---|---|
| 1 | T001, T002, T003 | 0 | 3 |
| 2 | T004, T005 | 0 | 2 |
| 3 | T006, T008, T010, T012 | 0 | 4 |
| 4 | T007 | 0 | 1 |
| 5 | T009 | 0 | 1 |
| 6 | T011, T013 | 0 | 2 |
| 7 | T014, T015, T016, T018 | 0 | 4 |
| 8 | T017, T019 | 0 | 2 |
| 9 | T020 | 0 | 1 |
| 10 | T021 | 0 | 1 |
| 11 | T022 | 1 | 0 |
| 12 | T023 | 0 | 1 |

## Critical path

T001 -> T005 -> T006 -> T007 -> T009 -> T011 -> T014 -> T017 -> T020 -> T021 -> T022 -> T023

## Dependencies

```
T001 ─> T005 ─> T006 ─> T007 ─┐
T002 ─────────> T008 ─────────┴─> T009 ─> T011 ─┐
T002, T005 ───> T010 ──────────────────> T011   ├─> T014 T015 T016 ─> T017 ─> T020 ─> T021 ─> T022 ─> T023
T003 ─> T012 ─> T013 (needs T009) ───────────────┘          T011+T013 ─> T018 ─> T019 ────────^
T003 ─> T004 ───────────────────────────────────────────> T020
```
