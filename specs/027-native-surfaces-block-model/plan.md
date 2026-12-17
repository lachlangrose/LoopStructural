# Implementation plan: Surfaces and block model from the Rust engine

**Feature**: `027-native-surfaces-block-model` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Start condition

The build branch is `feat/027-native-surfaces-block-model` (worktree
`LoopStructural-rs-027`). It is `feat/024-native-splay-fault` at `8abde140` (specs 016 to
024 and 029) plus `5834b927`: the gradient scale fix of spec 025 and the spec 027
documents. Line numbers below are those of `5834b927`.

The spec has no `[NEEDS CLARIFICATION]` item. The clarifications of 2026-12-17 are not
open points here.

## Open points

| Id | Question | Recommended default | Blocks |
|---|---|---|---|
| OP1 | Which marching cubes table? The skimage Lewiner code (the `.pyx`) is not in the installed package, only its tables. | Our own table, made in code (D3): the vertices are on the cell edges, at the same places as skimage. An ambiguous face always joins the corners below the value, so 2 cells that share a face agree (no crack). SC-001 and SC-002 measure the distance at the vertices (their text says "for the vertices"), so a different triangulation of the same edge points gives the distance 0. The rare interior vertex of a Lewiner sub-case is a known small difference. | none |
| OP2 | SC-013 needs "the cut or fault surface" inside a crossed cell, and the sign of a vertex. The FR-005 mesh is a marching cubes approximation; the true field needs new evaluations (FR-001 forbids them). What is the measure? | Inside a crossed cell, the cut or fault surface is the zero set of the trilinear interpolation of the node values of the cut or fault field at the 8 corners of the cell (D5). The clip puts each boundary vertex on that set (bisection to the precision of `f64`). SC-013 measures the sign, the kept side and the distance with this interpolation. | none |
| OP3 | The engine has no region at the junction of a splay (spec 024 uses fixed values, not a region). FR-006 says a splay ends on the kept side of the main fault. | The surface of a splay is clipped to the side of each main fault that holds the centre of the splay (the sign of coordinate 0 of the main fault at the splay centre), as an `Abut` region that only the surface uses (D6). The splay field does not change. | none |
| OP4 | Colours: a history colour is numbers or text. FR-008 needs 8-bit RGBA. | Numbers (3 or 4, from 0 to 1): `round(v * 255)` for r, g, b; alpha 255. Text `#rrggbb` or `#rrggbbaa`: the hex bytes, alpha 255. Other text, or no colour: grey `[128, 128, 128, 255]`; no report entry (Python gives a random colour there). All golden cases have numbers. | none |
| OP5 | SC-009 and story 5 need "a second reader". The viewer reader cannot be a dependency (the viewer repo is read only and is not in this workspace). | A `pytest` test reads the files with the Python `vtk` package (in the `.venv`, version 9.6.2) and compares with an `.npz` that a Rust example writes. The test is skipped when `vtk` is not installed. The Rust tests of the IO package also read the files back with a small test-only parser. | none |
| OP6 | The new golden data of SC-001, SC-002 and SC-004 (full Python meshes, node values, block model ids). Where, and in which form? | One file `tests/model_golden/cases/<case>/surfaces.npz` for each of the 16 cases: for each Python surface its vertices (`float32`, as skimage makes them), triangles (`int32`), name; for each feature its node values on the surface grid (`float32`, the values that skimage uses); the unit ids at the 100 x 100 x 50 cell centres (`int16`). Compressed. A new script `tests/native/make_surface_references.py` writes them from the version 2 recipes. | S7 |
| OP7 | Normals: what convention? | As skimage `descent` (confirmed by a run of skimage 0.25): the normal is `-grad / |grad|`, and the triangle order gives `(v1 - v0) x (v2 - v0)` along `+grad`. The gradient at a vertex is the linear interpolation along its edge of the central differences of the node values (one-sided at the grid edge), as skimage. In a crossed cell, the gradient is that of the trilinear interpolation of the block values. A vertex with no finite gradient gets the normal `[NaN; 3]`. | none |
| OP8 | The order of the stratigraphic surfaces. | Python `get_isovalues` order, as read: youngest group first; in a group, youngest unit first. The golden test checks the order of the names against the Python reference file (D8). | none |
| OP9 | SC-005 needs 2 thread counts on one model. The model has no way to change its thread count after the load. | New `Model::set_threads(&mut self, threads: usize)`. It changes only the pool that `run` uses. | none |
| OP10 | Which features does a result name as stale (FR-013)? | The stale features (`Model::stale()`) that the request evaluates, and the features that they need (`needs`, transitive), in build order. | none |
| OP11 | The name and place of the common IO package (FR-018). | `packages/loop_io_core`, crate `loop-io-core`, standard library only. Module names copy the viewer: `object.rs` (the data structure), `vtk/xml_write.rs` (the writer). A ROADMAP line records the decision (spec: before the plan starts; done in the plan commit). | S1 |

## Answers

<!-- The answers to OP1 to OP11. -->

- Build note (2026-12-17, T005/T008): `clip_cells` is `pub(crate)` (its `CaseTable` argument is crate-private). The public entry is `surfaces::clip::clip_surface(grid, values, iso, src, threads) -> Mesh` (kernel with the crossed cells skipped, then the clipped cells). The `margin` closure type is the alias `MarginFn<'a>`.
- OP1 to OP11 (2026-12-17): the user told this build session to take the recommended
  defaults. The managing session got the list for a check. All defaults apply.
- T015 findings (2026-12-17, build decisions; the spec text is not changed):
  - OP8 corrected. The first reading of `get_isovalues` was wrong. Python order is: oldest
    group first; in a group, the lowest unit first; then the faults in model order. FR-004
    says "in the order of Python", so D8 changes to this order (task T022).
  - SC-002 matches the surfaces by (feature, value), not by name. The v3 converter renames
    duplicate unit names (`series3` -> `series3_2`, `series3_4`), and Python keeps only the
    last of two equal names. A Python surface with 0 vertices (value -inf) matches an engine
    `Skipped` entry or no engine surface of that feature.
  - SC-004 uses the rule of spec 020 (`tests/update_fault.rs`
    `gold_cut_cases_give_the_reference_unit_ids`, and the table "Changed references" of
    `specs/020-geological-history/verification.md`): a reference -1 above the top boundary
    of the youngest group is its top unit; a reference id that is not a unit of the engine
    history is not compared. A case with no compared cell (Python "Group ... not found":
    all ids -1) prints the fact and does not fail.
  - `surfaces.npz` stores the vertices as float64 (task T023). Python adds the origin in
    float64; float32 storage has a step of 0.5 at y = 7.5e6 (`ex_advanced_1`).
  - A surface whose value is equal to the node values on a box face (`an_flat_layers`
    `unit_0` at z = 0) is degenerate: noise of 1e-13 in the node values selects the cells.
    SC-002 does not compare the vertices of such a surface that are within 1e-6 L of that
    box face, and prints the count.
- T015 second run (2026-12-18, managing session decision):
  - SC-002: the order is checked only inside one feature. A Python surface that the spec
    020 history changes is listed as "changed by spec 020" with its reason from the table
    "Changed references" of `specs/020-geological-history/verification.md`, and does not
    fail. A difference that the table does not explain (the group order `strati` before
    `strati2` in `ex_basic_6` and `ex_basic_7`) does not fail either; `verification.md`
    records it as a possible spec 020 defect, with the evidence.
  - SC-004: the 99.5 % counts only the cells that the spec 020 rule compares and that are
    farther than 1e-3 L from a unit boundary, a cut or a fault. The test also prints the
    agreement of all cells. `ex_advanced_1`: the known spec 020 difference; the test
    asserts at most 72 far cells that differ, and at most the measured SC-002 distances.

## Summary

Stage S1 makes the common IO package: the data structure of the live-link objects and a
VTK XML writer (poly data and image data). Stage S2 makes the marching cubes kernel on
node values, with the NaN mask of Python, vertex normals and a fixed order. Stage S3 makes
the surface grid, the block model grid and the choice of values. Stage S4 makes the exact
end at cuts and faults: the crossed cells, the values of each fault block at their corners,
and the clip. Stage S5 puts the surface requests on `Model`: isosurfaces, stratigraphic
surfaces and fault surfaces, with the report of the surfaces left out. Stage S6 puts the
block model on `Model`. Stage S7 makes the Python references and the golden tests. Stage S8
writes the export end to end and reads it with a second reader. Stage S9 measures the time
limits and records the result.

The engine already gives the values of a feature at points, with forced sides
(`ModelSnapshot::feature_value` with `sides`), the unit ids (`lookup_units`) and the fault
displacement (`FaultChain::displacement`). The new code reads the snapshot only. It never
solves and never changes the model.

## Facts confirmed in the code

Paths are under `packages/loop_model_core/src/` unless the path has a package name.

- `model/mod.rs`: `ModelSnapshot { chain: FaultChain, features: Vec<Option<Arc<Feature>>>,
  groups: Arc<Vec<Group>>, bounds: BoundingBox, basement: Option<i64> }`. `Feature { name,
  field: SupportField, order: Vec<usize> (faults, restore order), regions: Vec<Region> }`.
  `Group { name, feature: Option<usize>, ids: Vec<i64>, boundaries: Vec<f64> }` (length
  units + 1, NaN: no value). `PAR_MIN_POINTS = 512`.
- `model/eval.rs`: `feature_value(&self, f, p, sides: &[Side], restored: &[bool]) -> f64`
  (NaN outside the regions); `in_regions` (private); `map_points` (private; ordered
  `par_iter().collect()`, so the order is fixed for each thread count); `lookup_units(points,
  threads)`; `feature_values(index, points, threads)`.
- `fault/mod.rs`: `FaultChain { faults: Vec<Arc<Fault>>, block: BlockSettings }`. `Fault {
  frame: [SupportField; 3], cutters: Vec<usize>, regions: [Vec<Region>; 3], profile,
  displacement, steps }`. `Side::{Free, Absent, Hanging, Foot}`. `BlockSettings::side_epsilon`
  (1e-9 at load, `load.rs:225`).
- `fault/restore.rs`: `force_side(v, side, eps)`; `FaultChain::frame_value(fault,
  coordinate, p, sides, restored)` applies `regions[coordinate]` and then evaluates
  `frame[coordinate]` at `frame_point`; `frame_value_batch`; `displacement(fault, world)`.
- `fault/region.rs`: `Region::{Sign {positive, fault, vector, point}, Unconformity {field,
  faults, value, sign}, Abut {positive, fault, normal, centre}}`; `contains(chain, p, sides,
  restored) -> bool`. `Sign` and `Abut` use strict signs; `Unconformity` is `v <= value`
  (`sign`) or `v >= value`.
- `api.rs`: `Model` is in the inline module `engine`; its fields are private. A child module
  of `engine` (file `src/api/engine/<name>.rs`) can read them. `evaluate_feature`,
  `evaluate_ids`, `evaluate_fault_frame`, `stale()`, `run` (private, pool of `threads`),
  `is_fault`, `is_blocked_fault`, `is_external` (private), `indices`, `fault_indices`,
  `order`, `needs`, `callback`. `evaluate_ids` gives `UnsupportedEvents` or `Blocked` for a
  model that cannot give the ids.
- `history/resolve.rs`: `History { groups (oldest first), basement: Option<HistoryUnit>, .. }`;
  `HistoryGroup { name, function, units (oldest first), boundaries, .. }`; `HistoryUnit {
  name, id, colour: Option<Colour>, thickness }`. `recipe.rs:41` `Colour::{Text(String),
  Numbers(Vec<f64>)}`.
- `recipe.rs:271` `BoundingBoxEntry { local_origin, local_rotation, maximum, nsteps: [i64;
  3], origin }`. The engine bounds are `BoundingBox::new(origin, maximum)` (`load.rs:234`):
  the box is in world coordinates. All 33 golden cases have the identity rotation.
- `loop_common_core::transform::RigidTransform` (`to_local`, `to_world`).
- Python: `LoopIsosurfacer.fit` (`LoopStructural/utils/_surface.py`) evaluates
  `regular_grid(local=False, order='C')` (`np.linspace(origin, maximum, nsteps)` on each
  axis), uses `marching_cubes(values, iso, spacing=step, mask=~isnan)` and adds the origin.
  skimage casts the values to `float32` and refuses a value outside `[min, max]`
  (`ValueError`, then Python logs a warning and gives no surface). The default value and the
  count rule are in the spec Context. `BaseGeologicalFeature.surfaces` names a surface
  `name` if there is one value and one name, else `f"{name}_{value}"`.
- Python block model: `cell_centres()` gives `nsteps - 1` cells on each axis, x fastest
  (`order="F"`), centres at `origin + (i + 0.5) * step`, `step = (maximum - origin) /
  (nsteps - 1)`.
- Viewer (read only): `loop3d-protocol` `DataArrayDesc { id, name, association, data_type,
  buffer, offsets, value_map: Option<Vec<ValueMapEntry>>, .. }`, `ValueMapEntry { id: u32,
  name, colour: [u8; 4] }`, block model parameters `origin`, `cell_sizes`, `cells`.
  `loop3d-io` `VtkGrid { origin, cell_sizes, cells: [u64; 3], point_arrays, cell_arrays }`,
  `VtkPoly { points: Vec<[f64; 3]>, triangles: Vec<[u32; 3]>, .. }`, `VtkValues::{Float(Vec<f64>),
  Integer(Vec<i64>)}`, writer `vtk/write.rs` (ASCII `.vtu`, `{value:?}` for `f64`).
- `packages/loop_common_core/tools/check_layers.py` forbids `static`, `OnceLock` and
  `thread_local` in the engine crates, and the names `BoundingBox`, `RigidTransform` and 9
  others outside `loop_common_core`.

## Technical context

- Rust 2024 workspace. Crates `loop_model_core` (feature `recipe`, optional `parallel`)
  and the new `loop_io_core`. Python only for the reference script and one reader test.
- One new crate; `loop_model_core` gets the dependency `loop-io-core` (path, workspace).
  `loop_io_core` has no dependency. No other new dependency.
- Test machine for SC-006 to SC-008: Apple M2 Pro, 10 cores, 16 GB, macOS 15 (Darwin
  24.6), `cargo test --release`.
- Run the commands of `.dev-tools/project.json`, one cargo command at a time. Timing tests
  run 1 time each, in the final wave only.

## Constitution check

| Rule | Status |
|---|---|
| Test: `pytest` | Met. One new test file `tests/native/test_vtk_export.py` (skipped with no `vtk`). |
| Format: `black .` | Met for the new Python files. |
| Lint: `ruff check LoopStructural packages` | Met. No production Python changes. |
| Merge gate | Met: `pytest` and `ruff` before merge. |
| Numpy docstrings, type hints, py39 | Met in the new script and test. |
| `ROADMAP.md` is the source of truth | The IO package decision (FR-018) is recorded with the plan commit. Step "surfaces and block model" is recorded as built in S9. |
| Independent, reversible stages | Met: S1 to S9 below. |
| `GeologicalModel` API boundary | Met: no change. |
| QGIS plugin separate | Not affected. |
| Specs under `specs/NNN-name/` | Met. |
| release-please per path | A new package path `packages/loop_io_core` is added to the `exclude-paths` of `.` (the root Python package), as the other Rust packages. No release component of its own (the other Rust crates have none). |
| Amendments by pull request | No amendment. |
| VII smallest change | Met. One kernel for all surfaces (isosurface, stratigraphic, fault). The exact end reuses `feature_value` with forced sides; 2 small functions are new (`Region::margin`, `FaultChain::frame_value_uncut`). Only one writer (VTK XML). |

## Design decisions

### Stage order

| Stage | Content | Test on its own | Needs |
|---|---|---|---|
| S1 | IO package: data structure and VTK XML writer (D1, D2) | IO unit tests, SC-014 | none |
| S2 | Marching cubes kernel on node values (D3) | kernel unit tests | S1 |
| S3 | Grids and value choice (D4) | FR-002, FR-007, grid edge cases | S2 |
| S4 | Exact end at cuts and faults (D5, D6) | clip unit tests | S2 |
| S5 | Surface requests on `Model` (D7, D8, D9) | US1 to US3, US6, edge cases | S3, S4 |
| S6 | Block model on `Model` (D10) | US4, edge cases | S3 |
| S7 | Python references and golden tests (D11) | SC-001 to SC-004, SC-013 | S5, S6 |
| S8 | Export end to end and second reader (D12) | US5, SC-009, SC-012 | S5, S6 |
| S9 | Timing, determinism, records (D13) | SC-005 to SC-008 | S7, S8 |

### D1. The data structure (FR-010, FR-018; S1; OP11)

New crate `packages/loop_io_core` (`Cargo.toml`: `name = "loop-io-core"`, `version.workspace`,
`edition.workspace`, no dependencies). Add it to the workspace `members` and to
`[workspace.dependencies]` as `loop-io-core = { path = "packages/loop_io_core" }`.

`src/lib.rs`: `pub mod object; pub mod vtk;` and re-exports of all public names below.

`src/object.rs`:

```rust
/// The part of an object that the values of an array belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Association { Vertex, Cell, Object }

/// The values of an array. `components` values make one item, item after item.
#[derive(Clone, Debug, PartialEq)]
pub enum Values { Float(Vec<f64>), Integer(Vec<i64>), Text(Vec<String>) }

/// One entry of the value map of an integer array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueMapEntry { pub id: i64, pub name: String, pub colour: [u8; 4] }

/// One named array of an object.
#[derive(Clone, Debug, PartialEq)]
pub struct DataArray {
    pub name: String,
    pub association: Association,
    /// The number of values for one vertex, cell or object (1 or more).
    pub components: usize,
    pub values: Values,
    /// Only for `Values::Integer`.
    pub value_map: Option<Vec<ValueMapEntry>>,
}

/// A triangulated surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub name: String,
    /// World coordinates.
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub data: Vec<DataArray>,
}

/// The frame of a rotated block model: world = rotationᵀ · local + origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame { pub origin: [f64; 3], pub rotation: [[f64; 3]; 3] }

/// A regular grid of cells parallel to the axes of its frame.
#[derive(Clone, Debug, PartialEq)]
pub struct BlockModel {
    pub name: String,
    /// The corner with the lowest coordinates, in the frame of the block model.
    pub origin: [f64; 3],
    pub cell_sizes: [f64; 3],
    pub cells: [u64; 3],
    /// `None`: the frame is the world frame.
    pub frame: Option<Frame>,
    /// Cell arrays are x fastest.
    pub data: Vec<DataArray>,
}

/// One object of the live link.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelObject { Surface(Surface), BlockModel(BlockModel) }

impl DataArray {
    /// Check the length: vertex count, cell count or 1, times `components`.
    pub fn check(&self, count: usize) -> Result<(), ObjectError>;
}
impl Surface { pub fn check(&self) -> Result<(), ObjectError>; }   // indices, lengths
impl BlockModel { pub fn cell_count(&self) -> usize; pub fn check(&self) -> Result<(), ObjectError>; }

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectError { pub object: String, pub reason: String }   // + Display, Error
```

The array names that the engine uses (constants in `object.rs`): `NORMALS = "normals"`
(vertex, 3 components, float), `VALUE = "value"` (object, float), `FEATURE = "feature"`
(object, text), `UNIT = "unit"` (object, text), `COLOUR = "colour"` (object, 4 components,
integer 0 to 255), `UNIT_ID = "unit_id"` (cell, integer, with the value map),
`DISPLACEMENT = "displacement"` (cell, float). A feature value array of the block model has
the feature name as its name.

The viewer `ValueMapEntry::id` is `u32`; this structure uses `i64`, because a unit id can be
-1. The merge (FR-018) maps it. Record this in the Handover.

### D2. VTK XML writer (FR-019; S1)

`src/vtk/mod.rs`: `mod xml_write; pub use xml_write::*;`.

`src/vtk/xml_write.rs`:

```rust
/// What a write left out. One warning for each write that left something out.
#[derive(Clone, Debug, PartialEq)]
pub struct WriteWarning { pub object: String, pub left_out: Vec<String> }  // + Display
#[derive(Debug)]
pub struct WriteError(pub String);                                         // + Display, Error, From<io::Error>

/// Write a surface as an ASCII `.vtp` file (PolyData).
pub fn write_vtp(surface: &Surface, out: &mut dyn std::io::Write)
    -> Result<Option<WriteWarning>, WriteError>;
/// Write a block model as an ASCII `.vti` file (ImageData).
pub fn write_vti(block: &BlockModel, out: &mut dyn std::io::Write)
    -> Result<Option<WriteWarning>, WriteError>;
/// Write the object to `path`; the suffix is `.vtp` or `.vti` (added if the path has another one).
pub fn write_object(object: &ModelObject, path: &std::path::Path)
    -> Result<(std::path::PathBuf, Option<WriteWarning>), WriteError>;
```

- Format: `<VTKFile type="PolyData" version="1.0" byte_order="LittleEndian"
  header_type="UInt64">`, ASCII `DataArray`s, as the viewer `vtk/write.rs` (`f64` as
  `{v:?}`, `nan` for NaN, `escape` of names). `Float` → `Float64`, `Integer` → `Int64`.
- Poly data: `Points` (`Float64`, 3 components), `Polys` with `connectivity` and `offsets`
  (`Int64`). Vertex arrays → `PointData`; cell arrays → `CellData`. `normals` is written
  with `NumberOfComponents="3"` and `PointData Normals="normals"`.
- Image data: `WholeExtent="0 nx 0 ny 0 nz"`, `Origin`, `Spacing` = `cell_sizes`, no
  `Direction` (identity). Cell arrays → `CellData` (x fastest, as VTK).
- Left out (named in the one warning, in this order, each only if present): `value map`
  (each array with a value map), `colour` and the other object arrays (VTK field data is
  ignored by the viewer, so the writer writes no field data), `text arrays`, `object name`,
  `frame` (block model with a frame). The warning text: `"<object>: the VTK XML file does
  not hold <list>; they are left out"`. An object name is always left out, so each write
  gives exactly 1 warning (SC-009).
- A failed `check()` gives `WriteError` before any byte is written.

### D3. Marching cubes kernel (FR-001, FR-003, FR-014, FR-015; S2; OP1, OP7)

New module `src/surfaces/mod.rs` (`pub mod surfaces;` in `lib.rs`, not gated: the kernel
needs no recipe) with `mod table; pub mod kernel; pub mod grid; pub mod clip;`.

`src/surfaces/grid.rs` (S3 also uses it):

```rust
/// A regular grid of nodes: `nodes[k]` values on axis k, from `origin` with `step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeGrid { pub origin: [f64; 3], pub step: [f64; 3], pub nodes: [usize; 3] }
impl NodeGrid {
    /// The world point of node (i, j, k).
    pub fn point(&self, i: usize, j: usize, k: usize) -> [f64; 3];
    /// The node index, x fastest: i + nodes[0] * (j + nodes[1] * k).
    pub fn index(&self, i: usize, j: usize, k: usize) -> usize;
    /// All node points, x fastest.
    pub fn points(&self) -> Vec<[f64; 3]>;
    pub fn cell_count(&self) -> [usize; 3];   // nodes - 1
}
```

The engine uses x-fastest order for its node arrays. (Python uses `order='C'`, z fastest;
the reference script reorders its values to x fastest.)

`src/surfaces/table.rs`:

- `pub(crate) struct CaseTable { cases: Vec<Vec<[u8; 3]>> }` (256 entries; each item is 3
  cell-edge numbers 0 to 11). `CaseTable::new()` makes it in code each time (no `static`):
  for case bits `b` (corner c is "above" when `value >= iso`), on each of the 6 faces join
  the crossed edges in segments. A face with 4 crossed edges (ambiguous) joins the 2 corners
  that are below the value (the "below" corners are connected), so the rule depends only on
  the 4 face corners. Then join the segments in closed loops (start at the lowest edge
  number), orient each loop so that the "above" corners are on the left when seen from
  outside the cell, and make a fan of triangles from the first vertex of the loop.
- Corner order: corner c = (c & 1, (c >> 1) & 1, (c >> 2) & 1) in (i, j, k). Edge order:
  the 4 x edges (j, k) = (0,0), (1,0), (0,1), (1,1), then the 4 y edges, then the 4 z edges.

`src/surfaces/kernel.rs`:

```rust
/// One triangulated isosurface, before it becomes an IO `Surface`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Make the isosurface of `values` (one value for each node of `grid`, x fastest) at `iso`.
/// A cell with a NaN corner gives no triangle (the mask of Python). `skip(cell)` true: the
/// cell gives no triangle (the clip makes the triangles of these cells).
pub fn isosurface(grid: &NodeGrid, values: &[f64], iso: f64,
                  skip: &dyn Fn(usize) -> bool) -> Mesh;

/// The values of Python: no value: the mean of the smallest and the largest finite value;
/// `Count(n)`: n values from min + 5 % of the range to max - 5 % (n = 1 gives min + 5 %).
pub fn choose_values(values: &[f64], choice: &Isovalues) -> Vec<f64>;

#[derive(Clone, Debug, PartialEq)]
pub enum Isovalues { Mean, Count(usize), Values(Vec<f64>) }
```

- A vertex is on a cell edge, at `t = (iso - a) / (b - a)` from the node with value `a`. A
  vertex is keyed so that a vertex that cells share is one vertex: `Key::Node(index)` when
  `t == 0` or `t == 1` (the value is equal to a node value), else `Key::Edge(lower node,
  axis)`. Thus there is no duplicate vertex (edge case "value equal to a node value").
  A triangle with 2 equal keys is removed.
- A value outside `[min, max]` of the finite node values gives an empty mesh (as skimage).
- The cells are visited in index order (x fastest), and the vertices are numbered in the
  order of their first use. Thus the output is the same for each thread count (FR-014).
- Normals as OP7. The kernel is one thread: the grid evaluation is the parallel part.

### D4. Grids and value choice (FR-002, FR-007, FR-008; S3)

In `src/surfaces/grid.rs`:

```rust
/// The surface grid of Python: `nodes` nodes on each axis from `bounds.origin` to `bounds.maximum`.
/// Fewer than 2 nodes on one axis gives `Err` with the axis.
pub fn surface_grid(bounds: &BoundingBox, nodes: [usize; 3]) -> Result<NodeGrid, String>;
/// The cell centres of Python: `cells` cells on each axis that fill the box; centre i is
/// `origin + (i + 0.5) * size`. Returns the centres x fastest, the cell size.
pub fn cell_centres(bounds: &BoundingBox, cells: [usize; 3]) -> Result<(Vec<[f64; 3]>, [f64; 3]), String>;
```

- `step[k] = (maximum[k] - origin[k]) / (nodes[k] - 1)`, the default `nodes` is the recipe
  `nsteps`. The default `cells` is `nsteps - 1`. 0 cells on one axis gives `Err`.
- The grid is in the coordinates of `origin` and `maximum` of the box, as Python (`local =
  False`). For a box with a `local_rotation` that is not the identity, the block model gets
  `frame = Some(Frame { origin: local_origin or [0; 3], rotation: local_rotation })`; the
  points are the same as Python. A surface stays in the coordinates of the box, which are the
  world coordinates of the engine.

### D5. Exact end at cuts and faults (FR-006; S4; OP2)

New code in `src/fault/region.rs`:

```rust
impl Region {
    /// A signed value that is >= 0 (Unconformity) or > 0 (Sign, Abut) exactly where `contains`
    /// is true: Sign and Abut: the forced frame value (or the plane value), times +1 for the
    /// positive side and -1 else; Unconformity: `value - v` (sign) or `v - value`. NaN where
    /// the value is NaN.
    pub fn margin(&self, chain: &FaultChain, p: [f64; 3], sides: &[Side], restored: &[bool]) -> f64;
}
```

`contains` stays as it is; a unit test checks `contains == (margin > 0)` (Sign, Abut) and
`contains == (margin >= 0)` (Unconformity) on 1000 points.

New code in `src/fault/restore.rs`:

```rust
/// As `frame_value`, but with no region of the coordinate applied (the uncut value).
pub fn frame_value_uncut(&self, fault: usize, coordinate: usize, p: [f64; 3],
                         sides: &[Side], restored: &[bool]) -> f64;
```

New code in `src/model/eval.rs`:

```rust
/// Value of `f` at `p` with no region applied (the uncut value).
pub fn feature_value_uncut(&self, f: &Feature, p: [f64; 3], sides: &[Side], restored: &[bool]) -> f64;
```

`src/surfaces/clip.rs` holds the crossed-cell part. It does not know the model: the caller
gives closures.

```rust
/// The field of one surface request, as the clip sees it.
pub struct ClipSource<'a> {
    /// The faults that split the surface (`Feature::order`, or the `cutters` of a fault).
    pub faults: Vec<usize>,
    /// Coordinate 0 of each fault of `faults` at each grid node (free sides), x fastest.
    pub fault_values: Vec<Vec<f64>>,
    /// The number of regions (cuts) of the feature.
    pub regions: usize,
    /// The uncut value at a point with forced sides.
    pub uncut: &'a (dyn Fn([f64; 3], &[Side]) -> f64 + Sync),
    /// The margin of region r at a point with forced sides.
    pub margin: &'a (dyn Fn(usize, [f64; 3], &[Side]) -> f64 + Sync),
    /// The number of faults of the chain (the length of a side vector).
    pub chain_len: usize,
    /// The side epsilon of the chain.
    pub epsilon: f64,
}

/// The cells that a fault or a cut crosses, in index order, with the faults and regions of each.
pub fn crossed_cells(grid: &NodeGrid, values: &[f64], src: &ClipSource) -> Vec<CrossedCell>;
pub struct CrossedCell { pub cell: usize, pub faults: Vec<usize>, pub regions: Vec<usize> }

/// The triangles of the crossed cells, clipped, added to `mesh` (cell order, then block order).
pub fn clip_cells(grid: &NodeGrid, cells: &[CrossedCell], iso: f64, src: &ClipSource,
                  table: &CaseTable, mesh: &mut Mesh, threads: usize);
```

Rules:

1. **Crossed by a fault.** Cell c is crossed by fault k of `faults` when the 8 corner
   values of `fault_values[k]` are all finite, one is > `epsilon` and one is <
   `-epsilon`. A cell with a NaN fault corner is not split by that fault: the parts join
   there (spec: the split ends at the edge of the support).
2. **Crossed by a cut.** A cell with at least 1 NaN and at least 1 finite feature value
   at its corners is a candidate. For each region r, `margin(r, corner, free sides)` at the
   8 corners: the cell is crossed by r when all 8 are finite and the signs differ (one inside,
   one outside). A candidate with no crossing region gives no triangle (the mask of Python).
3. **Blocks.** For a crossed cell, the side vector of a corner is `Hanging` for each
   crossing fault with a positive corner value and `Foot` for a negative one (`Free` for the
   other faults of the chain). The blocks of the cell are the distinct side vectors of its 8
   corners, in the order of the first corner that has them. With no crossing fault, the
   cell has one block (all `Free`).
4. **Values of a block.** At the 8 corners: `u = uncut(corner, block sides)` and, for each
   crossing region, `m_r = margin(r, corner, block sides)`. These are the only evaluations
   that are not on the full grid (FR-001). A block with a NaN in `u` or in an `m_r` gives
   no triangle.
5. **Triangles of a block.** `CaseTable` triangles of the 8 values `u` at `iso` (the same
   edge rule as D3; vertices on cell edges).
6. **Clip.** For each triangle, clip with each function g in this order: each crossing fault
   k (`g = s_k * trilinear(fault corner values)`, `s_k = +1` for `Hanging`), then each
   crossing region (`g = trilinear(m_r)`). Keep the part with `g >= 0`. A triangle edge whose
   end values have opposite signs is cut at the root of the trilinear g on the segment,
   found by 60 bisection steps (no field evaluation). The kept polygon (3 to 5 vertices)
   becomes a fan of triangles.
7. **Vertices.** A vertex on a cell edge that is not cut by the clip uses the D3 key with the
   block: vertices of the same block on the same edge are one vertex; on an edge that a
   neighbour cell that is not crossed shares, the key is the D3 key, so the parts join with
   no gap where the values are equal. A clip vertex is new (no key).
8. **Normals.** The gradient of the trilinear interpolation of `u`, as OP7.
9. **Order and threads.** The values of steps 4 to 6 are computed in parallel over the
   crossed cells (`map_points` order), and the triangles are added in cell order, then
   block order. Thus the mesh is the same for each thread count.

"Fault block" of the spec = one block of step 3. "Crosses a fault" (spec) is measured with
the trilinear fault values (OP2).

### D6. Surfaces of faults with ends (FR-005, FR-006; S4, S5; OP3)

A fault surface is the isosurface 0 of coordinate 0 of the fault (`frame_value`, free
sides). Its `ClipSource`: `faults` = `Fault::cutters` (a faulted fault is split at each
cutting fault; spec 022); `regions` = `Fault::regions[0]` (abut regions of spec 023, cut
regions); `uncut` = `frame_value_uncut(index, 0, ..)`; `margin(r, ..)` =
`regions[0][r].margin(..)`.

A splay (OP3): for each main fault M of the splay, add one extra region `Region::Abut {
positive, fault: M, normal, centre }` to the surface regions only. `positive` is the sign
of `frame_value(M, 0, splay centre)`; `normal` and `centre` are those of M (as the abut
planes of spec 023, `extents::abut_planes`). The splay centre is the `centre` of the splay
fault geometry (`FaultGeometry`). The engine field of the splay does not change.

The surface ends at the edge of the support: a node outside the support has NaN, and the
D3 mask removes the cell. There is no clip to the ellipsoid.

### D7. Surface requests on `Model` (FR-001 to FR-005, FR-011 to FR-016; S5; OP10)

New child module of `engine`: `src/api/engine/surfaces.rs` (declared `mod surfaces;` in the
inline `mod engine` of `api.rs`). Public types in `src/surfaces/report.rs` (re-exported from
`lib.rs`):

```rust
/// Why a surface is not in the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The value is outside the values of the field on the grid, or the mesh is empty.
    NoSurface,
    /// The feature has no finite value on the grid.
    NoValues,
    /// The unit boundary has no value (NaN), or the unit is the lowest unit and has no base.
    NoBoundary,
    /// The feature is blocked (its text gives the reason of the update).
    Blocked,
    /// The feature has no field.
    NotBuilt,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    pub feature: String,
    pub unit: Option<String>,
    pub value: Option<f64>,
    pub reason: SkipReason,
}
/// The result of a surface request.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceResult {
    pub surfaces: Vec<loop_io_core::Surface>,
    pub skipped: Vec<Skipped>,
    /// FR-013 (OP10).
    pub stale: Vec<String>,
}
```

`Model` methods (all `&self`):

```rust
/// The isosurfaces of one feature (foliation, fault coordinate 0 by the fault name, or an
/// external feature). `nodes`: the node counts of the surface grid (default: the box `nsteps`).
pub fn isosurfaces(&self, feature: &str, values: &Isovalues, nodes: Option<[usize; 3]>)
    -> Result<SurfaceResult, ModelError>;
/// The stratigraphic surfaces. `units`: only these units (`None`: all). `tops`: the top of
/// each unit, else the base.
pub fn stratigraphic_surfaces(&self, units: Option<&[String]>, tops: bool, nodes: Option<[usize; 3]>)
    -> Result<SurfaceResult, ModelError>;
/// The fault surfaces. `faults`: only these faults (`None`: all faults of the model).
pub fn fault_surfaces(&self, faults: Option<&[String]>, nodes: Option<[usize; 3]>)
    -> Result<SurfaceResult, ModelError>;
/// Set the number of threads of the evaluations (OP9).
pub fn set_threads(&mut self, threads: usize);
```

Rules:

- One feature: evaluate the full grid one time (`feature_values` in `run`, or the callback
  for an external feature), make the clip source, then all values one after the other with
  the same node values and the same crossed cells (FR-001). An external feature has no
  fault and no cut: the kernel only.
- Errors for one named feature (FR-012): unknown name → `UnknownFeature`; blocked (`blocked_features`
  or `is_blocked_fault`) → `Blocked { features: vec![name] }`; no field → `not_built(name)`;
  a grid with fewer than 2 nodes on an axis → `Recipe { path: "nodes", reason }`.
- A request for all (`stratigraphic_surfaces(None, ..)`, `fault_surfaces(None, ..)`): a
  blocked or not built group function or fault is not an error. It gives a `Skipped` entry
  with `Blocked` or `NotBuilt` for each of its surfaces (the unit name for a group), and the
  other surfaces are made. A named unit or fault that is not in the model → `UnknownFeature`.
- A value with no surface → `Skipped { reason: NoSurface, value: Some(v) }` (FR-015). A
  feature with no finite node value → one `Skipped { reason: NoValues, value: None }`.
- Surface names: isosurface `"{feature}_{value}"` with Rust `{value}` text, or the feature
  name when there is one value; stratigraphic surface: the unit name; fault surface: the
  fault name. Object arrays: `value`, `feature`, and for a unit `unit` and `colour`
  (OP4). Vertex array `normals`.
- The result never solves: all methods take `&self` and read `self.snapshot`.

### D8. Stratigraphic surfaces (FR-004; S5; OP8)

For each group of `history().groups` (oldest first, Python order; see Answers) and each unit (lowest first): the
value is `boundaries[k]` (base) or `boundaries[k + 1]` (top) of the built group
(`snapshot.groups` by name, as `boundary_values`). NaN → `Skipped { NoBoundary, unit }`.
The top of the top unit has no value in Python (`inf`): NaN gives `NoBoundary` too. The
surfaces of one group are made from one evaluation of its group function. A model with no
group gives an empty result.

### D9. Fault surfaces (FR-005; S5)

For each fault of the model in build order (`order` filtered by `is_fault`): value 0 of
coordinate 0, with the D6 clip source. The surface name is the fault name, `feature` is the
fault name, `value` is 0.

### D10. Block model (FR-008, FR-009, FR-011 to FR-013; S6)

In `src/surfaces/report.rs`:

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockModelRequest {
    /// Cell counts. `None`: the box `nsteps` minus 1 on each axis.
    pub cells: Option<[usize; 3]>,
    /// Features whose values each cell gets (FR-009).
    pub features: Vec<String>,
    /// Add the total fault displacement (FR-009).
    pub displacement: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct BlockModelResult {
    pub block_model: loop_io_core::BlockModel,
    pub skipped: Vec<Skipped>,
    pub stale: Vec<String>,
}
```

`Model::block_model(&self, request: &BlockModelRequest) -> Result<BlockModelResult, ModelError>`:

- The unit ids are `evaluate_ids` at the cell centres (D4), so the checks and the errors are
  those of `evaluate_ids`; -1 outside the box. The array `unit_id` (cell, integer) has the
  value map: one entry for each unit of each group (oldest group first, oldest unit first),
  then the basement: `{ id, name: unit name, colour }` (OP4). The group of each unit is in
  a second cell-less object array `unit_group` (text, one value for each value map entry,
  the same order), because the value map has no group field.
- Each requested feature: `evaluate_feature` at the centres → a float cell array with the
  feature name. A named feature that is blocked or not built gives the error of D7.
- `displacement`: `evaluate_displacement` → float cell array `displacement`.
- `origin` = the box origin, `cell_sizes` = the cell size of D4, `cells`, `frame` (D4),
  `name = "block model"`.
- SC-008: the block model adds only the centre computation and the copy to `lookup_units`.

### D11. Python references and golden tests (SC-001 to SC-004, SC-013; S7; OP6)

New script `tests/native/make_surface_references.py` (numpy docstrings, type hints,
`black`). For each case of SC-002 (16 cases: the names of SC-002, with
`ex_basic_7_fault_parameters_a` to `d` as 4): load the version 2 `recipe.yaml` with
Python, build the model, and write `tests/model_golden/cases/<case>/surfaces.npz`:

- `surface_names`: the names of `get_stratigraphic_surfaces()` then `get_fault_surfaces()`,
  in Python order; for each name `n` at index i: `v{i}` (vertices, `float32`), `t{i}`
  (triangles, `int32`), and `feature{i}`/`value{i}` (text, float).
- For each feature used (each group function and each fault): `nodes__<feature>`: the
  values at the nodes of the surface grid, reordered to x fastest, `float32`.
- `block_ids`: `model.evaluate_model` at the cell centres of 100 x 100 x 50 cells (D4
  formula), x fastest, `int16`.
- `nsteps`, `origin`, `maximum`.

Rust tests in `tests/golden_surfaces.rs` (helpers in `tests/common/surfaces.rs`: `npz`
read with `npyz`/`zip`, a point-to-mesh distance with a uniform bucket grid, the
trilinear measure of OP2):

- **SC-001**: for each surface, run `surfaces::kernel::isosurface` on the Python node
  values (as `f64`) and the value; compare with the Python mesh at the vertices, both
  directions, max distance <= 1e-6 x largest box side, for the vertices farther than 2 grid
  cell sizes from the engine fault and cut surfaces (the fault surfaces of the model and the
  stratigraphic surfaces of the unconformity values, from the SC-002 build).
- **SC-002**: build each case from its version 3 recipe (`common::v3::v3_recipe`), make the
  stratigraphic and fault surfaces, compare with the Python meshes by name: vertex
  distance <= 1e-3 x largest box side with the same exclusion. The names and their order
  must be equal (OP8). One `#[test]` for each case. `ex_advanced_1_map_with_faults` can fail
  for the known OP8 reason of spec 020; that test asserts and, if it fails, the failure is
  recorded in `verification.md` (no `#[ignore]`).
- **SC-003**: `an_flat_layers`: each vertex of each stratigraphic surface at the known
  depth (from `tests/model_golden/analytic.py`); `an_fault_throw`: each fault vertex on the
  known plane; tolerance 1e-3 x largest box side.
- **SC-004**: `block_model` with 100 x 100 x 50 cells against `block_ids`: 100 % of the
  cells farther than 1e-3 x largest box side from a unit boundary, a cut or a fault (by the
  vertex distance to the engine surfaces of the case), and at least 99.5 % of all cells.
- **SC-013**: `an_fault_throw`, `an_fault_tip`, `ex_basic_6_unconformities_and_faults`,
  `an_erosional_unconformity`: with the trilinear measure of OP2 in the cell of the triangle
  centroid: 0 triangles with vertices of opposite fault sign beyond the side epsilon; each
  vertex on its kept side (signed distance >= -1e-6 x side); each clip vertex within 1e-6 x
  side of the zero set; and past the support edge of the fault of `an_fault_tip` the surface
  has 0 boundary edges that are not on the box faces.

### D12. Export end to end (FR-019, SC-009, SC-012; S8; OP5)

New example `packages/loop_model_core/examples/export_surfaces.rs` (`required-features =
["recipe"]`): `export_surfaces <recipe> <out_dir>`: load, `update`, write all stratigraphic
and fault surfaces (`<out_dir>/<name>.vtp`) and the block model (`block_model.vti`) with
`loop_io_core::vtk::write_object`, print the warnings, and write `<out_dir>/expected.npz`
with the same arrays (for the Python reader test).

- **SC-012** (Rust test `tests/export_surfaces.rs`): `an_erosional_unconformity` from the
  version 3 recipe to files; the test runs in Rust only (no Python in the process).
- **SC-009** (Rust): for 3 cases (`an_flat_layers`, `an_fault_throw`,
  `an_erosional_unconformity`), write and read back with the test parser of
  `loop_io_core/tests/common/read.rs`; same vertices, triangles, cells, vertex and cell
  arrays, each coordinate within 1e-9 x largest box side; exactly 1 warning, which names the
  value map, `colour` and the object name.
- **Second reader** (`tests/native/test_vtk_export.py`, `pytest.importorskip("vtk")`):
  run the example (`cargo run --release --example export_surfaces`) for the same 3 cases
  into `tmp_path`, read each file with `vtkXMLPolyDataReader` / `vtkXMLImageDataReader`,
  compare with `expected.npz` (same tolerance).

### D13. Determinism and time (FR-014, SC-005 to SC-008; S9)

- **SC-005** (`tests/golden_surfaces.rs`, feature `parallel`): for `an_fault_throw`,
  `ex_basic_6_unconformities_and_faults`, `an_erosional_unconformity`: build once,
  `set_threads(1)` then `set_threads(8)`, the same requests; the surfaces and the block
  model must be equal bit for bit (`==` on the IO structures; NaN normals compared by bits).
  The solve runs once, so the CG thread difference does not enter.
- **SC-006** (`tests/surface_timing.rs`, `#[ignore]`, run once in the final wave):
  100 x 100 x 100 nodes of a curved analytic field, `isosurface` on 1 thread, at most 0.2 s.
- **SC-007** (same file, `#[ignore]`): all stratigraphic and fault surfaces of
  `ex_advanced_1_map_with_faults` on 100 x 100 x 50 nodes, 1 thread, compared with the
  Python time that `make_surface_references.py --time ex_advanced_1_map_with_faults` prints
  (1 run, recorded in `verification.md`); at most 50 %.
- **SC-008** (same file, `#[ignore]`): `block_model` of 100 x 100 x 50 cells against
  `evaluate_ids` at the same 500,000 centres on `ex_basic_4_multiple_groups`: ratio at most
  1.05 (1 run each).

## Components and files

| File | Change | Stage |
|---|---|---|
| `Cargo.toml` (workspace) | member and dependency `loop-io-core` | S1 |
| `.release-please-config.json` | `packages/loop_io_core` in `exclude-paths` of `.` | S1 |
| `packages/loop_io_core/Cargo.toml` (new) | D1 | S1 |
| `packages/loop_io_core/src/lib.rs` (new) | D1 | S1 |
| `packages/loop_io_core/src/object.rs` (new) | D1 | S1 |
| `packages/loop_io_core/src/vtk/mod.rs` (new) | D2 | S1 |
| `packages/loop_io_core/src/vtk/xml_write.rs` (new) | D2 | S1 |
| `packages/loop_io_core/tests/common/read.rs` (new) | test parser (D12) | S1 |
| `packages/loop_io_core/tests/vtk_write.rs` (new) | D1, D2 tests, SC-014 | S1 |
| `packages/loop_model_core/Cargo.toml` | dependency `loop-io-core`; example `export_surfaces` | S2, S8 |
| `packages/loop_model_core/src/lib.rs` | `pub mod surfaces;` and re-exports | S2, S5 |
| `packages/loop_model_core/src/surfaces/mod.rs` (new) | D3 | S2 |
| `packages/loop_model_core/src/surfaces/table.rs` (new) | D3 | S2 |
| `packages/loop_model_core/src/surfaces/kernel.rs` (new) | D3 | S2 |
| `packages/loop_model_core/src/surfaces/grid.rs` (new) | D3, D4 | S2, S3 |
| `packages/loop_model_core/src/surfaces/clip.rs` (new) | D5 | S4 |
| `packages/loop_model_core/src/surfaces/report.rs` (new) | D7, D10 types | S5 |
| `packages/loop_model_core/src/fault/region.rs` | `Region::margin` | S4 |
| `packages/loop_model_core/src/fault/restore.rs` | `frame_value_uncut` | S4 |
| `packages/loop_model_core/src/model/eval.rs` | `feature_value_uncut` | S4 |
| `packages/loop_model_core/src/api.rs` | `mod surfaces;` in `engine`, `set_threads` | S5 |
| `packages/loop_model_core/src/api/engine/surfaces.rs` (new) | D6 to D10 | S5, S6 |
| `packages/loop_model_core/examples/export_surfaces.rs` (new) | D12 | S8 |
| `packages/loop_model_core/tests/surfaces_kernel.rs` (new) | D3, D4 tests | S2, S3 |
| `packages/loop_model_core/tests/surfaces_clip.rs` (new) | D5, D6 tests | S4 |
| `packages/loop_model_core/tests/surfaces_model.rs` (new) | US1 to US4, US6, edge cases, SC-010 | S5, S6 |
| `packages/loop_model_core/tests/common/surfaces.rs` (new) | golden helpers | S7 |
| `packages/loop_model_core/tests/golden_surfaces.rs` (new) | SC-001 to SC-005, SC-013 | S7, S9 |
| `packages/loop_model_core/tests/export_surfaces.rs` (new) | SC-009, SC-012 | S8 |
| `packages/loop_model_core/tests/surface_timing.rs` (new) | SC-006 to SC-008 | S9 |
| `tests/native/make_surface_references.py` (new) | D11 | S7 |
| `tests/model_golden/cases/<16 cases>/surfaces.npz` (new) | D11 | S7 |
| `tests/native/test_vtk_export.py` (new) | D12 | S8 |
| `ROADMAP.md` | IO package decision (plan commit); step built (S9) | plan, S9 |
| `specs/027-native-surfaces-block-model/{baseline.md, verification.md}` | records | first, last |

No change: `src/fault/{gradient, nearest, profile, grid_field}.rs`, `src/history/*`,
`src/instructions/*`, `src/load.rs`, `src/save.rs`, `loop_interpolation_core`,
`loop_common_core`, the Python packages, the WASM package, the viewer repo.

## Test strategy

**Stated cases** (`tests/surfaces_kernel.rs`, `tests/surfaces_clip.rs`,
`tests/surfaces_model.rs`). Analytic fields on small grids, and small inline version 3
recipes as in `tests/update_abutting_fault.rs`:

- Kernel: a plane field gives a flat mesh at the exact depth; a sphere field gives a
  closed mesh (each edge in 2 triangles); a value equal to a node value gives no duplicate
  vertex; NaN corners give no triangle; value outside the range gives an empty mesh;
  normal sign as OP7; same output twice.
- Table: for all 256 cases, the faces of 2 cells that share a face agree (the segments
  on the shared face are equal); each case gives closed loops.
- Grid: default nodes = `nsteps`; caller nodes; fewer than 2 nodes → error; cell centres of
  Python; `choose_values` for `Mean`, `Count(1)`, `Count(5)`.
- `Region::margin` agrees with `contains` (1000 points, each variant).
- Clip: a step field across a vertical fault (2 blocks): 0 triangles cross, boundary
  vertices on the fault (1e-12), the 2 parts end on the fault; a fault whose support ends in
  the grid: past the support edge the mesh has no boundary edge; a flat cut: the mesh ends
  on the cut.
- Model: US1 scenarios 1 to 5 (`an_flat_layers` geometry inline), US2 scenarios 1 to 3,
  US3 scenarios 1 to 4, US4 scenarios 1 to 4, US6 scenarios 1 and 2 (2 foliations; an
  external feature counter shows that the other feature is not evaluated), each edge case
  of the spec (SC-011), SC-010 (a counting factory: 0 calls during the requests).

**Golden cases**: D11. **Export**: D12. **Time and determinism**: D13.

**Commands** (in `packages/loop_model_core` and `packages/loop_io_core`): `cargo fmt
--check`, `cargo clippy --all-targets -- -D warnings` (and with `--features parallel`),
`cargo test --release` one test file at a time; `python3
packages/loop_common_core/tools/check_layers.py`; `ruff check LoopStructural packages`;
`black --check` of the 2 new Python files; `pytest tests/native/test_vtk_export.py`.

**Baseline**: the known failure `update_fault gold_uncut_advanced_1_gives_the_reference_unit_ids`
stays. No test asserts bit-equality of solved values across thread counts.

## Requirement coverage

| Requirement | Plan part | Test |
|---|---|---|
| FR-001 | D3, D5 step 4, D7 (one evaluation for all values) | `surfaces_model` |
| FR-002 | D4 | `surfaces_kernel` |
| FR-003 | D3 normals, D7 names and arrays | `surfaces_model` |
| FR-004 | D8 | US1, SC-002 |
| FR-005 | D6, D9 | US2, SC-002 |
| FR-006 | D5, D6 | `surfaces_clip`, SC-013 |
| FR-007 | D3 `choose_values` | `surfaces_kernel` |
| FR-008 | D4, D10, OP4 | US4, SC-004 |
| FR-009 | D10 | US4 scenarios 3, 4 |
| FR-010 | D1 | `vtk_write` |
| FR-011 | D7 (`&self`) | SC-010 |
| FR-012 | D7 errors and `Skipped` | edge cases |
| FR-013 | D7 `stale` (OP10) | US6 scenario 2 |
| FR-014 | D3, D5 step 9 | SC-005 |
| FR-015 | D7 `NoSurface` | US3 scenario 3 |
| FR-016 | all Rust; D12 | SC-012 |
| FR-017 | D11 | SC-001, SC-002 |
| FR-018 | D1 (crate with no dependency) | SC-014 |
| FR-019 | D2 | SC-009 |
| SC-001 | D11 | `golden_surfaces` |
| SC-002 | D11 | `golden_surfaces` |
| SC-003 | D11 | `golden_surfaces` |
| SC-004 | D11 | `golden_surfaces` |
| SC-005 | D13 | `golden_surfaces` (parallel) |
| SC-006 | D13 | `surface_timing` |
| SC-007 | D13 | `surface_timing` + Python time |
| SC-008 | D13 | `surface_timing` |
| SC-009 | D12 | `export_surfaces`, `test_vtk_export.py` |
| SC-010 | D7 | `surfaces_model` |
| SC-011 | test strategy | `surfaces_model` |
| SC-012 | D12 | `export_surfaces` |
| SC-013 | D5, D11 (OP2 measure) | `golden_surfaces` |
| SC-014 | D1 | `cargo test` in `packages/loop_io_core` |

Gaps: none. Notes: SC-001 and SC-013 use the measures of OP1 and OP2. SC-004 can fail
for `ex_advanced_1_map_with_faults` (known, spec Risks).

## Cascade

- Spec 028 reads `SurfaceResult`, `BlockModelResult` and the D1 types; its plan must name
  them (Handover).
- Specs 025 and 026: a folded feature or a region of spec 026 gets its surfaces through
  `feature_value` and `Region::margin`. A new `Region` variant must add a `margin` arm.

## Handover

For spec 028 and later specs:

- **IO package** `loop-io-core`: `Surface`, `BlockModel`, `Frame`, `DataArray`, `Values`,
  `Association`, `ValueMapEntry` (`id: i64`; the viewer has `u32`), `ModelObject`, the
  array names of D1; `vtk::{write_vtp, write_vti, write_object, WriteWarning, WriteError}`.
  The crate has no dependency, so it can move into the viewer `loop3d-io` as it is.
- **Requests**: `Model::{isosurfaces, stratigraphic_surfaces, fault_surfaces,
  block_model, set_threads}`; `surfaces::{Isovalues, SurfaceResult, BlockModelResult,
  BlockModelRequest, Skipped, SkipReason}`.
- **Kernel**: `surfaces::kernel::isosurface(grid, values, iso, skip)` on node values (x
  fastest), `surfaces::grid::{NodeGrid, surface_grid, cell_centres}`.
- **Exact end**: `Region::margin`, `FaultChain::frame_value_uncut`,
  `ModelSnapshot::feature_value_uncut`. A new region kind adds a `margin` arm.
- **Example**: `cargo run --example export_surfaces <recipe> <out_dir>`.
