# Implementation plan: Native tetrahedral mesh with fast element lookup

**Feature**: `014-native-tetmesh` | **Spec**: `specs/014-native-tetmesh/spec.md`
| **Status**: Draft 2026-12-06

## Start condition

This plan changes the module `mesh` of the common crate
`packages/loop_common_core`. That crate and module are made by spec 013
(stage S1 and S2). They do not exist in this worktree yet (checked with
`git ls-files`, 2026-12-06: only `packages/loop_interpolation_core` has Rust
code). The plan uses the shapes that the Handover of spec 013 names
(`TetraSupport`, `Order`, `Location`, `RigidTransform`, `BoundingBox`,
`StructuredGrid3D`, `CoreError`).

Task T001 MUST stop and report if one of these is missing or has another
shape: `loop_common_core::mesh::{Order, Location, TetraSupport}`,
`loop_common_core::{RigidTransform, StructuredGrid3D}`, the feature
`parallel`. The planner read 8 code files (Python supports, tests and the
plans of 011 and 013). The planner did NOT read Rust code, because none
exists yet.

## Open points

Each open point has a default. The tasks use the default. No open point
blocks a task. The maintainer can change a default before the task starts.

| Id | Question | Default (used by the tasks) | Tasks that use it |
|---|---|---|---|
| OP1 | Name of the type. The spec says "tet mesh". Specs 011 and 013 and the Handover of 013 say `TetraSupport`. | Keep `TetraSupport`. A new name would need a cascade into 011, 013 and 015. | all |
| OP2 | Fixture of TetGen files for SC-003. TetGen is not installed on this computer (`which tetgen` gives nothing). | The maintainer makes `box.node`, `box.ele`, `box.neigh` with TetGen for a box 100 x 60 x 40 (max volume 4 000, quality switch `-q1.2`; the exact command goes in `tests/data/tetgen/README.md`). Until then the task makes a stand-in set: a script converts the existing mesh `packages/loop_common/tests/{nodes,elements,neighbours}.txt` (752 nodes, 2582 tetrahedra) to TetGen text. SC-003 stays UNCONFIRMED with the stand-in. The task says so in `measurements.md`. | T-fixture, T-quality |
| OP3 | Orientation of an element ("inverted", FR-008, story 2 scenario 2). The sign of the volume depends on the node order, and the Python split-grid elements may have both signs. | Signed volume `V = det[v1-v0, v2-v0, v3-v0] / 6`. `Orientation::Positive` (used by the TetGen reader) rejects `V <= 0`. `Orientation::Any` (used by the split grid and by `TetraSupport::new` callers that choose it) rejects only an empty element (`|det| <= 1e-14 * L^3`, `L` = longest edge). The fixture task checks that TetGen output has `V > 0` with this sign. If all fixture elements have `V < 0`, the task flips the sign in the reader (one constant, `TETGEN_SIGN`), and records it. | T-core, T-tetgen |
| OP4 | Neighbour column rule. Python split-grid `get_neighbours` has its own column order (centre tetrahedron first). TetGen writes neighbour `i` across the face opposite node `i`. | The mesh always uses the TetGen rule: `neighbours(e)[i]` is the element across the face opposite local node `i`, or `NO_NEIGHBOUR`. SC-005 compares each neighbour row as a sorted set (border = `NO_NEIGHBOUR`), not column by column. The shared-face list (`Faces.pairs`) has the order of Python (see D4), so edge-jump rows keep the Python order. | T-core, T-split |
| OP5 | P2 edge node order. Python has two rules: `P2TetMesh` (split grid) numbers edge nodes by first use; `P2UnstructuredTetMesh` (`_build_from_bbox`) numbers them by sorted vertex pair. The spec asks for the order of "the P2 support of Python". | Both rules, one enum `EdgeNumbering { FirstUse, Sorted }` in `p2.rs`. `from_grid` with `Order::P2` uses `FirstUse`. The TetGen reader and `new_p2_from_p1` use `Sorted`. The local order of the 6 edge nodes is the same in both: `[e23, e03, e01, e12, e13, e02]` at positions 4 to 9 (checked in `_p2_structured_tetra.py` and `_3d_p2_tetra.py`). | T-p2, T-split, T-tetgen |
| OP6 | The reader for P2 files. TetGen `-o2` files have 10 nodes per element in an order that the planner could not check. | The reader takes only 4-node elements. For `Order::P2` it adds the edge nodes (OP5, `Sorted`). A file with 10 nodes per element gives `MeshError::UnsupportedNodeCount { found: 10 }`. | T-tetgen |
| OP7 | Which Python lookup is the baseline of SC-001, SC-002 and SC-007 (C-008). The spec says the Python lookup "checks every cell against every element". That is true for `_aabb.py` (dense). But `UnStructuredTetMesh._initialise_aabb` (`_3d_unstructured_tetra.py:226`) now bins each element by its cell range, with no dense compare. `TetMesh` (split grid) has no table: it uses the grid. | The baseline script measures both: (a) `UnStructuredTetMesh` built from the same nodes, elements and neighbours (build time, and query time of `evaluate_shape` for 500 000 points); (b) `TetMesh.get_element_for_location` for the split grid. SC-001 uses (a) for all meshes (like for like: a lookup that does not use the grid). (b) is recorded for information. If (a) is already fast, the task keeps the 5 % target and reports the result. C-007 allows a changed number with a recorded reason. | T-baseline, T-timing |
| OP8 | Second derivative of the shape functions. Spec 015 needs it for the P2 steepness (`evaluate_d2`). FR-006 asks only for shape functions and gradients. | Not in this spec (principle VII). The mesh gives `bary_gradients(e)` (constant gradients of the 4 barycentric coordinates). Spec 015 builds second derivatives from them. The face quadrature of 011 (`Faces.quadrature`) is also not here: spec 015 builds it from `Faces`. | T-shape |
| OP9 | Tolerance "of spec 008" for SC-008 and FR-012. The planner did not find one number in spec 008. | Use the numbers of spec 011 for the same quantity: values `1e-8` times the field scale, gradients `1e-6` times `|g|`. For shape functions with a unit scale: absolute `1e-10` for values and `1e-8` for gradients. The task records them in `measurements.md`. | T-shape |
| OP10 | Cell size of the lookup table (D5). | About one element per cell: `h = cbrt(V_box / n_elements)`, at most 2048 cells per axis, at most `max(64, 4 * n_elements)` cells in total. T-timing may change `h` and the caps if SC-001 or SC-007 fail, and records the change (C-007). | T-lookup, T-timing |

## Answers

(empty)

## Summary

Rewrite the module `mesh` of `loop_common_core`. The type `TetraSupport`
becomes a validated, read-only mesh of P1 and P2 tetrahedra. It is made from
nodes and elements (`TetraSupport::new`), from TetGen text or files
(`read_tetgen`, `read_tetgen_paths`) or from a structured grid
(`TetraSupport::from_grid`). After it is made, the mesh does not know where it
came from. The element lookup uses one oriented bounding box of the nodes and a
regular lookup table in the axes of that box. Each table cell lists the
elements whose padded box touches it. A point goes to one cell, and the first
element in the list that holds it wins (lowest index, C-006). The batch lookup
runs in parallel behind the feature `parallel`. The mesh also gives shape
functions and their gradients (P1 and P2), the neighbours, the shared faces
(for edge-jump rows), and a quality report. Python gets no change except two
scripts in the tools folder (reference export and timing baseline).

## Technical context

- Python evidence (read 2026-12-06):
  - `packages/loop_common/src/loop_common/supports/_3d_structured_tetra.py`
    (`TetMesh`): `tetra_mask_even = [[7,1,2,4],[6,2,4,7],[5,1,4,7],[0,1,2,4],
    [3,1,2,7]]`, `tetra_mask = [[0,6,5,3],[7,3,5,6],[4,0,5,6],[2,0,3,6],
    [1,0,3,5]]`. A cell is even when `i + j + k` is even. Element index is
    `5 * cell + local`. Cells run with x fastest, then y, then z. The cell
    corners are `x = [0,1,0,1,0,1,0,1]`, `y = [0,0,1,1,0,0,1,1]`,
    `z = [0,0,0,0,1,1,1,1]`
    (`geometry/_structured_grid_3d.py:265`). `_BARYCENTRIC_TOLERANCE = 1e-10`;
    the last matching tetrahedron of a cell wins.
  - `_p2_structured_tetra.py` (`P2TetMesh`): vertices first, then edge nodes
    numbered by first use; element = 4 corners + `[e23, e03, e01, e12, e13,
    e02]`. `evaluate_shape`: `N_i = (2 c_i - 1) c_i` for `i < 4`;
    `N4 = 4 c3 c2`, `N5 = 4 c0 c3`, `N6 = 4 c0 c1`, `N7 = 4 c1 c2`,
    `N8 = 4 c1 c3`, `N9 = 4 c0 c2`.
  - `_3d_p2_tetra.py` (`P2UnstructuredTetMesh._build_from_bbox`): edge nodes
    numbered by `np.unique` of the sorted vertex pairs; same local order.
  - `_3d_unstructured_tetra.py` (`UnStructuredTetMesh`): `shared_element_norm`
    is `cross(n1 - n0, n2 - n0)` of the 3 face nodes (not unit length);
    `shared_element_size = 0.5 * |norm|`. `_face_table.py`: pairs `(i, j)` come
    from `tril` of the neighbour matrix, so `i > j`, sorted by `i` then `j`;
    the 3 face nodes are the shared nodes in ascending order.
  - Existing tests: `packages/loop_common/tests/test_structured_support_reference.py`
    with `data/structured_support_reference.npz` (grids `unit` = origin 0, 4 x 4
    x 4 cells, step 1; `aniso` = origin `[10,-3,2]`, `[6,4,3]` cells, step
    `[0.5,2,1.5]`; `small` = 2 x 2 x 2 cells), and the mesh files
    `tests/nodes.txt`, `elements.txt`, `neighbours.txt` (numpy text, 0-based,
    `-1` for border).
- Rust: spec 013 puts `mesh/{mod.rs, tetra.rs, p2.rs}` in
  `packages/loop_common_core/src/mesh/` with `TetraSupport { order, nodes,
  elements, search, faces: Option<Faces>, frame: Option<RigidTransform>,
  digest }`. This spec replaces that module. The types `Search` and the
  field `faces: Option<..>` go away (see D1).
- The common crate has no host dependency. Its optional dependency is
  `rayon` (feature `parallel`). Dev dependency added by this spec:
  `serde_json` (tests read the JSON references).
- Reference computer, the Python environment and the timing method are the
  ones of spec 013 (OP10 there: median of 3 runs).

## Constitution check

| Rule of the constitution | Result | Evidence |
|---|---|---|
| Test: `pytest` | Pass | The plan adds only two Python tools (not tests). Each task that changes Python ends with `pytest`. Rust tests run with `cargo test --release` in `native.yml` (spec 013). |
| Format: `black .` | Pass | The two tools follow Black (line length 100). `cargo fmt --check` runs for Rust. |
| Lint: `ruff check LoopStructural packages` | Pass | The tools are under `packages/`, so Ruff checks them. They have numpy docstrings and type hints. |
| Merge gate: `pytest` and `ruff check` before merge | Pass | The last task runs both. |
| Code conventions: numpy docstrings, type hints, py39 | Pass | Tools use `from __future__ import annotations` and no syntax newer than py39. Rust items have `///` docs (clippy `-D warnings`). |
| `ROADMAP.md` is the source of truth; update it | Pass | The last task adds the mesh to the stage list (file `ROADMAP.md`). |
| Independent, reversible stages | Pass | The change is inside one module. The stages S1 to S6 of D9 each build and test alone. Nothing outside the common crate reads the old `Search` type (checked by T001 with `git grep -n -w Search`). |
| `GeologicalModel` API is a hard boundary | Pass | No Python API change (out of scope in the spec). |
| QGIS plugin in a separate repository | Pass | Not touched. |
| Features are under `specs/NNN-name/` | Pass | This file. |
| Release-please per package path | Pass | The change is in `packages/loop_common_core`, which has the entry of spec 013 (OP4 there). |
| Amendments | Not needed | The plan does not change the constitution. |

## Design decisions

### D1 Types and public API (FR-001, FR-005, FR-010)

File `packages/loop_common_core/src/mesh/mod.rs` (replaces the module of 013).
All fields are private. The mesh has no `&mut self` method (FR-005). The type
is `Send + Sync` (a test asserts it with a function that needs both bounds).

```rust
pub const NO_NEIGHBOUR: u32 = u32::MAX;   // also used as "no element" in Located
pub const NO_ELEMENT: u32 = u32::MAX;
pub const BARY_TOL: f64 = 1e-9;           // a point is in an element when min(bary) >= -BARY_TOL

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order { P1, P2 }                 // unchanged from 013

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation { Any, Positive }    // OP3

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location { pub element: usize, pub bary: [f64; 4] }   // unchanged from 013

/// Result of a batch lookup. `element[i] == NO_ELEMENT` and `bary[i]` all NaN: no element.
#[derive(Debug, Clone, PartialEq)]
pub struct Located { pub element: Vec<u32>, pub bary: Vec<[f64; 4]> }

/// Shared faces of neighbour elements, in the order of Python (D4).
#[derive(Debug, Clone, PartialEq)]
pub struct Faces {
    pub pairs: Vec<[u32; 2]>,     // [i, j], i > j, sorted by i then j
    pub nodes: Vec<[u32; 3]>,     // the 3 corner nodes of the face, ascending
    pub normals: Vec<[f64; 3]>,   // cross(n1 - n0, n2 - n0), not unit length
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb { pub origin: [f64; 3], pub axes: [[f64; 3]; 3], pub extent: [f64; 3] }
// axes: orthonormal rows. A local point p has box coordinates q = axes * (p - origin).

pub struct TetraSupport { /* private: order, nodes, elements, neighbours, faces, frame,
                             inv (D6), lookup (D5), digest */ }

impl TetraSupport {
    /// `elements` has `width` values for each element (4 for P1, 10 for P2).
    /// `neighbours`: None = make them; Some = check them against the elements
    /// (4 values for each element; `NO_NEIGHBOUR` for a border). Nodes are in the
    /// computational (local) frame; `frame` maps world to local (None = identity).
    pub fn new(order: Order, nodes: Vec<[f64; 3]>, elements: Vec<u32>,
               neighbours: Option<Vec<u32>>, orientation: Orientation,
               frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>;
    /// P1 elements -> P2 mesh. Adds the edge nodes with `EdgeNumbering::Sorted`.
    pub fn new_p2_from_p1(nodes: Vec<[f64; 3]>, elements: Vec<u32>, neighbours: Option<Vec<u32>>,
               orientation: Orientation, frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>;
    /// The split-grid mesh (D8). `grid.nsteps` counts nodes (as Python `P2TetMesh`).
    pub fn from_grid(grid: &StructuredGrid3D, order: Order,
               frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>;

    pub fn order(&self) -> Order;
    pub fn width(&self) -> usize;                       // 4 or 10
    pub fn n_nodes(&self) -> usize;
    pub fn n_elements(&self) -> usize;
    pub fn nodes(&self) -> &[[f64; 3]];
    pub fn element(&self, e: usize) -> &[u32];          // `width` node indices, Python order
    pub fn neighbours(&self, e: usize) -> [u32; 4];     // OP4
    pub fn faces(&self) -> &Faces;
    pub fn frame(&self) -> Option<&RigidTransform>;
    pub fn digest(&self) -> u64;                        // FNV-1a 64 of node bits and elements
    pub fn volume(&self, e: usize) -> f64;              // |V|
    pub fn barycentre(&self, e: usize) -> [f64; 3];     // mean of the 4 corners, local frame
    pub fn obb(&self) -> &Obb;
    pub fn locate(&self, p: [f64; 3]) -> Option<Location>;        // p in WORLD coordinates
    pub fn locate_batch(&self, points: &[f64]) -> Located;        // 3n values, WORLD
    pub fn locate_brute_force(&self, p: [f64; 3]) -> Option<Location>; // same predicate, all elements (tests)
    pub fn bary_gradients(&self, e: usize) -> [[f64; 3]; 4];      // local frame
    pub fn shape(&self, bary: [f64; 4]) -> [f64; 10];             // first `width` entries used
    pub fn shape_gradients(&self, e: usize, bary: [f64; 4]) -> [[f64; 3]; 10]; // local frame
    pub fn quality(&self) -> QualityReport;
}
```

The old `Search` enum, the field `search` and `Option<Faces>` of 013 are
removed. Every mesh has the table of D5 and the faces of D4. Unused entries of
`shape` and `shape_gradients` are 0.0 for P1.

Frame rule (FR-013): `locate` and `locate_batch` take WORLD points. They call
`frame.to_local` once for each point, then work in the local frame. The
returned barycentric coordinates are frame-free. `shape_gradients` and
`bary_gradients` are in the LOCAL frame; the caller uses
`RigidTransform::vector_to_world` (rule 2 of D3 in spec 013).

### D2 Errors (FR-007, FR-008; spec edge cases)

File `src/mesh/error.rs`. The type has `Display` and `std::error::Error`. It
is separate from `CoreError` (no change to the bindings of 013).

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum MeshError {
    /// A TetGen file is cut short, has a bad count or a bad number. `line` counts from 1.
    Read { file: String, line: usize, message: String },
    NonFiniteNode { node: usize },
    BadElementLength { len: usize, width: usize },
    NodeIndexOutOfRange { element: usize, node: u32 },
    EmptyElement { element: usize },                    // |det| <= 1e-14 * L^3, or not finite
    InvertedElement { element: usize, volume: f64 },    // Orientation::Positive and V <= 0 (OP3)
    UnusedNode { node: usize },
    NeighboursMismatch { element: usize, slot: usize }, // given neighbours differ from the elements
    NonManifoldFace { face: [u32; 3] },                 // 3 or more elements share a face
    UnsupportedNodeCount { found: usize },              // OP6
    BadGrid { reason: String },                         // from_grid: any nsteps < 2, or a step <= 0
}
```

Display text names the element, node, file or line, for example
`"element 17 has volume 0 or less"`, `"node 4 is not used by any element"`,
`"nodes file, line 12: expected 4 values, found 3"`. No function in the mesh
module panics for a bad input. Each check of D3 returns one of these.

### D3 Construction and checks (FR-001, FR-007, FR-008)

`TetraSupport::new` does these steps in this order. The first error stops it.

1. `elements.len() % width == 0` else `BadElementLength`. Every node
   coordinate finite else `NonFiniteNode`.
2. Each node index `< nodes.len()` else `NodeIndexOutOfRange` (first element,
   first node in the list).
3. For each element, the signed volume of the 4 corners `V` and the longest
   corner edge `L`. `|V| * 6 <= 1e-14 * L^3` or not finite: `EmptyElement`.
   With `Orientation::Positive` and `V <= 0`: `InvertedElement`.
4. Every node is in at least one element (all `width` entries count, so an
   edge node counts for P2) else `UnusedNode` (lowest unused node).
5. Make the neighbour table from the 4 corner faces (D4). If `neighbours` is
   given, compare it with the made table: a difference gives
   `NeighboursMismatch { element, slot }` (first difference). A node-count or
   length error of the given table is also `NeighboursMismatch { element: 0,
   slot: 0 }` with the length check done first.
6. Make `Faces` (D4), the per-element inverse matrices (D6), the lookup (D5),
   and the digest.

`new_p2_from_p1`: runs steps 1 to 3 on the 4-node elements, then
`p2::add_edge_nodes(&nodes, &elements, EdgeNumbering::Sorted)`, then `new` with
`Order::P2`.

### D4 Neighbours and faces (FR-001; OP4)

File `src/mesh/tetra.rs`, private functions.

- `fn build_neighbours(corners: &[[u32; 4]]) -> Result<Vec<u32>, MeshError>`:
  for each element `e` and slot `i`, the face is the 3 corner nodes other than
  corner `i`, sorted. Make the list of `(face, e, i)`, sort it by `face` then
  `e`. Two equal faces pair the two elements (each gets the other in its slot).
  Three equal faces: `NonManifoldFace`. A face that has no pair: `NO_NEIGHBOUR`.
- `fn build_faces(neighbours, nodes, elements) -> Faces`: for `e` ascending, for
  each neighbour `n` of `e` with `n < e`, in ascending order of `n`, add the
  pair `[e, n]`. The face nodes are the 3 nodes that both elements share
  (corner nodes only), ascending. `normals[k] = cross(nodes[f[1]] - nodes[f[0]],
  nodes[f[2]] - nodes[f[0]])`. This is the order of Python `_init_face_table`
  (`tril` of the pair matrix, `nonzero` order).

### D5 Element lookup (FR-002, FR-003, FR-004; SC-001, SC-002, SC-004, SC-007, SC-009)

File `src/mesh/lookup.rs`. Private struct `Lookup { obb: Obb, nc: [usize; 3],
inv_h: [f64; 3], pad: f64, starts: Vec<u32>, items: Vec<u32> }` (CSR table).
The lookup does not use any grid (FR-003).

**Oriented box** (`fn fit_obb(nodes_used: &[[f64; 3]], face_hint: &[([f64;3], f64)]) -> Obb`).
Three candidate axis sets are tried. The box of each is the min and max of the
corner nodes projected on the axes. The candidate with the smallest box volume
wins; a tie goes to the earlier candidate in this list.

1. World axes (identity).
2. Principal axes of the covariance of the corner nodes: the 3 x 3 symmetric
   matrix is diagonalised with the cyclic Jacobi method (at most 50 sweeps,
   stop when the off-diagonal norm is `< 1e-14` of the diagonal norm). Rows
   are sorted by the eigenvalue, largest first. Signs are chosen so that the
   largest component of each axis is positive.
3. Face axes: take the border faces (a `NO_NEIGHBOUR` slot) with their area
   and unit normal. Axis 1 is the normal of the border face with the largest
   area (lowest element index on a tie). Axis 2 is the normal of the largest
   border face whose `|n . axis1| < 0.9`, made orthogonal to axis 1 and
   normalised. Axis 3 is `axis1 x axis2`. If no such face exists, this
   candidate is skipped.

Candidate 3 makes a turned cube work: the covariance of a cube is the same in
all directions (candidate 2 gives any axes), but a cube has border faces.

**Table.** `pad = 1e-8 * Lmax`, where `Lmax` is the longest corner edge of all
elements. `h = cbrt(V_box / n_elements)` (OP10). `nc[d] = clamp(ceil(extent[d] / h), 1, 2048)`.
While `nc[0] * nc[1] * nc[2] > max(64, 4 * n_elements)`, set `h *= 1.26` and
compute `nc` again. `inv_h[d] = nc[d] / extent[d]` (if `extent[d] == 0`, then `nc[d] = 1` and `inv_h[d] = 0`).
For each element: the box coordinates of its 4 corners, the min and max per
axis, minus and plus `pad`, then the cell range
`lo[d] = clamp(floor(min[d] * inv_h[d]), 0, nc[d] - 1)` and
`hi[d]` the same for the max. Two passes (count, then fill) in element order,
so the items of a cell are in ascending element order. One thread builds the
table (SC-007 is one thread).

**Query** (`fn locate_local(&self, p: [f64; 3]) -> Option<Location>`):

1. If any coordinate is not finite: `None`.
2. `q = axes * (p - origin)`. If `q[d] < -pad` or `q[d] > extent[d] + pad` for
   any `d`: `None`.
3. Cell index from `q` with `floor(q[d] * inv_h[d])` clamped to `0..nc[d]-1`.
4. For each element in the cell list, in order: compute `bary` (D6). The first
   element with `min(bary) >= -BARY_TOL` is the answer. This is the tie rule
   of C-006 (lowest index), because every element that holds the point is in
   the list of its cell (the padding is larger than the tolerance).
5. No element: `None`.

`locate_brute_force` applies step 1 and step 4 to all elements in index order.
It is the reference of SC-004.

**Batch** (`locate_batch`): output vectors of length `n`, filled by
`fn fill(points: &[f64], element: &mut [u32], bary: &mut [[f64; 4]])`. With the
feature `parallel`: `par_chunks(4096)` of the points and the same chunks of the
output (`par_chunks_mut`), so the result does not depend on the thread count
(SC-009). Without the feature: one loop. A point outside gets `NO_ELEMENT` and
`[NaN; 4]`. A batch with `points.len() % 3 != 0` panics with a clear message
(a caller bug, not a data error); the bindings of 013 check the length first.

### D6 Barycentric coordinates, shape functions, gradients (FR-006, FR-012; SC-008)

File `src/mesh/tetra.rs` (P1) and `src/mesh/p2.rs` (P2).

- Per element, the matrix `E = [v1 - v0, v2 - v0, v3 - v0]` (columns) and its
  inverse `inv = E^-1`, stored as `[f64; 9]` row-major in `inv: Vec<[f64; 9]>`.
  `bary[1..4] = inv * (p - v0)`, `bary[0] = 1 - bary[1] - bary[2] - bary[3]`.
- `bary_gradients(e)`: `g_i` for `i = 1..3` is row `i - 1` of `inv`;
  `g_0 = -(g_1 + g_2 + g_3)`.
- `shape(bary)`: P1: `[b0, b1, b2, b3, 0, ...]`. P2: the formulas of
  `_p2_structured_tetra.py` (see Technical context).
- `shape_gradients(e, bary)`: P1: `g_i`. P2: for `i < 4`: `(4 b_i - 1) g_i`;
  `N4`: `4 (b3 g2 + b2 g3)`; `N5`: `4 (b0 g3 + b3 g0)`; `N6`: `4 (b0 g1 + b1 g0)`;
  `N7`: `4 (b1 g2 + b2 g1)`; `N8`: `4 (b1 g3 + b3 g1)`; `N9`: `4 (b0 g2 + b2 g0)`.
- The barycentric values equal the triple-product values of Python to the
  tolerance of OP9. A test shows it on 10 000 points per mesh.

### D7 P2 nodes (FR-001, FR-010; OP5)

File `src/mesh/p2.rs`:

```rust
pub enum EdgeNumbering { FirstUse, Sorted }
/// Adds one node at the midpoint of each edge. Returns the new node list and the
/// 10-node elements. Edge order inside an element (local positions 4 to 9):
/// (2,3), (0,3), (0,1), (1,2), (1,3), (0,2) of the corner list.
pub fn add_edge_nodes(nodes: &[[f64; 3]], p1: &[u32], numbering: EdgeNumbering)
    -> (Vec<[f64; 3]>, Vec<u32>);
```

- `FirstUse`: loop over elements in order, and over the edges in the order
  `(0,1), (0,2), (0,3), (1,2), (1,3), (2,3)` of the corners. The key is the
  sorted node pair. A new key gets index `n_nodes + count`.
- `Sorted`: the unique sorted pairs in lexicographic order; the key at rank
  `r` gets index `n_nodes + r`.
- Midpoint coordinates are `0.5 * (a + b)` (as Python).

### D8 TetGen reader (FR-007, FR-008; story 2)

File `src/mesh/tetgen.rs`. No dependency on a mesh generator (C-003).

```rust
pub struct TetgenSource<'a> { pub name: &'a str, pub text: &'a str }

pub fn read_tetgen(nodes: TetgenSource, elements: TetgenSource,
                   neighbours: Option<TetgenSource>, order: Order,
                   frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>;
pub fn read_tetgen_paths(nodes: &std::path::Path, elements: &std::path::Path,
                   neighbours: Option<&std::path::Path>, order: Order,
                   frame: Option<RigidTransform>) -> Result<TetraSupport, MeshError>;
```

Format rules (TetGen `.node`, `.ele`, `.neigh`):

- A line that is empty, or starts with `#` after trimming, is skipped. Text
  after `#` on a line is ignored. Line numbers in errors count all lines.
- `.node`: header `<n> <dim> <n_attr> <marker>`; `dim` MUST be 3. Then `n`
  lines `<index> x y z [attributes] [marker]`. The index of the first node (0
  or 1) sets the base; all later indices MUST follow in order (`base + k`).
  The reader uses only `x y z`. The nodes keep the file order.
- `.ele`: header `<n> <nodes_per_tet> <n_attr>`. `nodes_per_tet` 4 is
  accepted; 10 gives `UnsupportedNodeCount` (OP6). Then `n` lines
  `<index> n1 n2 n3 n4 [attributes]`. The node base of the nodes file is
  subtracted. A value below the base or above the last node gives
  `NodeIndexOutOfRange`.
- `.neigh`: header `<n> 4`. Then `n` lines `<index> a b c d`. `-1` is a
  border. The element base of the `.ele` file is subtracted from the others.
  The count `n` MUST equal the element count, else `Read`.
- A missing count, a short line, a value that is not a number, or a file that
  ends early: `Read { file: name, line, message }`.
- `order == P1`: `TetraSupport::new(P1, .., Orientation::Positive, frame)`.
  `order == P2`: `TetraSupport::new_p2_from_p1(.., Orientation::Positive, ..)`.
- `read_tetgen_paths` reads the 3 files with `std::fs::read_to_string` and uses
  the path text as `name`. An unreadable file gives `Read { file, line: 0,
  message: <io error text> }`.

The fixture and a stand-in conversion script are in D12.

### D9 Split grid (FR-010; story 3; SC-005)

File `src/mesh/split.rs`: `pub(super) fn split_grid(grid: &StructuredGrid3D,
order: Order) -> Result<(Vec<[f64; 3]>, Vec<u32>), MeshError>`, called by
`TetraSupport::from_grid`.

- Node `i + nx * (j + ny * k)` is `origin + step_vector * (i, j, k)` (same as
  the Python grid nodes; `nx, ny, nz = grid.nsteps`, each `>= 2`, else
  `BadGrid`; each step `> 0`).
- Cell `(i, j, k)` runs with `i` fastest, then `j`, then `k`. The 8 corner node
  indices are `corner_c = (i + dx_c) + nx * ((j + dy_c) + ny * (k + dz_c))` with
  `dx = [0,1,0,1,0,1,0,1]`, `dy = [0,0,1,1,0,0,1,1]`, `dz = [0,0,0,0,1,1,1,1]`.
  The 5 elements are `corner[mask[m][0..4]]` with the masks of Technical
  context (even cell: `tetra_mask_even`; odd cell: `tetra_mask`). Element
  index `5 * cell + m`.
- `Order::P1`: nodes and elements as above. `Order::P2`:
  `p2::add_edge_nodes(.., EdgeNumbering::FirstUse)`.
- `from_grid` then calls `TetraSupport::new(order, nodes, elements, None,
  Orientation::Any, frame)`. After that the mesh is like any other mesh; the
  lookup does not know the grid (FR-010).
- The neighbour table is made by D4, not ported from Python `get_neighbours`.
  SC-005 compares sorted rows (OP4).

### D10 Quality (FR-009; SC-003; C-004, C-005)

File `src/mesh/quality.rs`.

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementQuality { pub min_dihedral_deg: f64, pub radius_ratio: f64 }

#[derive(Debug, Clone, PartialEq)]
pub struct QualityReport {
    pub elements: Vec<ElementQuality>,
    pub min_dihedral_deg: f64,        // minimum over the mesh
    pub mean_min_dihedral_deg: f64,   // mean over the elements of the element minimum
    pub min_radius_ratio: f64,
    pub mean_radius_ratio: f64,
}
pub fn element_quality(corners: [[f64; 3]; 4]) -> ElementQuality;   // public: kiridashi may call it later (C-005)
```

- Dihedral angle at the edge between faces `i` and `j`: `acos(-n_i . n_j)`
  with `n_i`, `n_j` the OUTWARD unit normals of the faces opposite corner `i`
  and `j`, in degrees. A regular tetrahedron gives `acos(1/3) = 70.5288` degrees.
  The element value is the minimum of the 6 edges.
- Radius ratio `= 3 * r_in / R_circ` (1 for a regular tetrahedron).
  `r_in = 3 |V| / (sum of the 4 face areas)`. `R_circ` is the radius of the
  circumsphere: solve `2 (v_i - v0) . c = |v_i|^2 - |v0|^2` for `i = 1..3` and
  take `|c - v0|`.
- P2 elements use the 4 corners.
- `quality()` works for any mesh, so story 3 scenario 2 (split grid) and story
  2 scenario 1 (TetGen mesh) use the same function.

### D11 Parallel feature and threads (FR-004, FR-005; SC-009)

Only `locate_batch` uses `rayon`, behind `#[cfg(feature = "parallel")]` (D5).
The table build and the face and neighbour build are single-thread (SC-007
needs one thread; they are not hot paths). A test runs the batch on
`rayon::ThreadPoolBuilder::new().num_threads(n).build()?.install(..)` for `n`
= 1 and 8 and compares the results bit for bit.

### D12 Tests, fixtures and tools

Rust tests (folder `packages/loop_common_core/tests/`; one file for each
topic; each file starts with the stage of D13 that it checks):

| File | What it checks |
|---|---|
| `mesh_core.rs` | `new`: each `MeshError` variant with a small mesh (inverted, empty, unused node, node out of range, non-finite node, neighbours that disagree, 3 elements on one face). The error text names the element or node. Missing neighbours are made; a correct neighbours table passes. `Send + Sync`. `digest` changes if a node changes. |
| `mesh_lookup.rs` | SC-004: 10 meshes (the 3 grids of D12 reference, `thin` grid, the stand-in or TetGen fixture; each unturned and turned by a rotation of 45 degrees about x and y, in the NODES, `frame = None`); 1 000 000 random points each (fixed seed, own small PRNG in `tests/common/mod.rs`); `locate_batch` equals `locate_brute_force` for every point, including `None`. Also: points on faces, edges and nodes get the lowest index (C-006); non-finite points give `None` and do not panic; a mesh with a hole; the `thin` grid (thickness 1e-3 of length); an element with volume 1e-13 of the mesh volume is found; bary range of points inside is within `[-1e-9, 1 + 1e-9]`. The test with 1 000 000 points on 10 meshes can use 100 000 points when run in debug (`cfg!(debug_assertions)`). |
| `mesh_frame.rs` | SC-010: for a mesh with `frame = Some(T)` and the same mesh with its nodes moved to world and `frame = None`, 10 000 points give the same element and `bary` to 1e-9 (T is a rotation plus shift). |
| `mesh_parallel.rs` (`#[cfg(feature = "parallel")]`) | SC-009: 1 and 8 threads on 1 000 000 points on one mesh give equal `element` and `bary` (bit equal). |
| `mesh_shape.rs` | SC-008: the shape functions and gradients on 10 000 points for P1 and P2 equal the Python reference (OP9 tolerance). Also: the sum of the shape values is 1; the gradients of a linear field `a . x + c` (nodal values) are exact for P1 and P2. |
| `mesh_tetgen.rs` | Story 2: reads the fixture (with and without the neighbours file); a mutated neighbours file is rejected; a cut file gives `Read` with file and line; a node index out of range; a node that is unused; `1`-based and `0`-based node numbers; comment lines; 10 nodes per element gives `UnsupportedNodeCount`; `order = P2` gives an edge-node mesh with `Sorted` numbering. |
| `mesh_split.rs` | SC-005: for the 5 grids of the reference JSON, P1 and P2: nodes (relative 1e-12), elements (equal), neighbour rows (sorted sets equal), `Faces.pairs` and `Faces.nodes` (equal), `Faces.normals` (relative 1e-12). |
| `mesh_quality.rs` | A regular tetrahedron gives 70.5288 and 1.0; a sliver gives a small angle; the report of the split grid `unit` has the numbers that the task records; the report of the fixture is compared with SC-003 (OP2). |

Data files (folder `packages/loop_common_core/tests/data/`):

- `split_reference.json`: made by `tools/export_mesh_reference.py` from the
  Python supports. Closed keys: `{"grids": [{"name", "origin", "nsteps",
  "step_vector", "p1": {"nodes", "elements", "neighbours", "pairs", "face_nodes",
  "face_normals"}, "p2": {"nodes", "elements"}}]}`. The 5 grids: `unit`, `aniso`,
  `small` (the grids of the reference test), `rect` (nodes `[7, 5, 4]`, origin
  `[-3, 2, 1]`, step `[2, 0.7, 1.3]`) and `thin` (nodes `[9, 9, 3]`, origin 0,
  step `[1, 1, 0.001]`). The border value `-9999` is written as `-1`.
- `shape_p1.bin`, `shape_p2.bin`: little-endian `f64`, for one mesh (the split
  grid `aniso`, P1 and P2) and 10 000 points made with `numpy.random.default_rng(14)`
  inside the box. Record layout, repeated for each point: `x y z`, `bary[4]`,
  the element index as `f64`, `N[10]`, `dN[10 x 3]`. The Python side uses
  `evaluate_shape` and `evaluate_shape_derivatives`. The Rust test uses the same
  mesh from `from_grid` (so the element index is the same; a point on a face is
  excluded by the exporter: it skips points with `min(bary) < 1e-6`).
- `tetgen/box.node`, `box.ele`, `box.neigh`, `tetgen/README.md` (OP2).
  `tools/convert_text_mesh_to_tetgen.py` makes the stand-in set from
  `packages/loop_common/tests/{nodes,elements,neighbours}.txt` (`-1` stays
  `-1`; 0-based; element 0 has index 0).

Tools (folder `packages/loop_common_core/tools/`, Python, run by hand; they
need `loop_common` and numpy):

- `export_mesh_reference.py`: writes the data files above.
  Signature `main(out_dir: str) -> None`.
- `measure_lookup_baseline.py`: OP7. Writes `specs/014-native-tetmesh/baseline.json`:
  `{"cpu": str, "n_points": 500000, "n_elements": int, "runs": 3,
  "unstructured": {"build_s": float, "query_s": float}, "tetmesh_query_s": float}`
  (median of 3). Mesh: the split grid of `1000000` elements for the build (SC-007: a split grid with cells `[63, 63, 50]`, 992 250 elements) and the TetGen fixture for the
  query. The points are `default_rng(14)` uniform in the box of the mesh.
- `examples/lookup_timing.rs` (in the common crate): reads the same sizes,
  prints one JSON line `{"build_s", "query_s_1thread", "query_s_all_threads",
  "query_s_turned"}` (median of 3). The turned mesh is the same mesh with the
  nodes rotated 45 degrees about x and about y (SC-002).
- Output: `specs/014-native-tetmesh/measurements.md` (CPU, numbers, the ratios
  of SC-001, SC-002, SC-007, the decision on the targets, C-007).

### D13 Order of the stages

| Stage | Content | Gate |
|---|---|---|
| S0 | Start check; Python baseline and reference export (D12 tools); fixture (OP2) | T001 passes; `baseline.json` and the data files exist |
| S1 | `error.rs`, `mod.rs` types, `new` with checks, neighbours, faces, digest, `volume`, `barycentre`, D6 bary and shape for P1 | `mesh_core.rs` |
| S2 | `p2.rs` (edge nodes, P2 shape); `new_p2_from_p1` | `mesh_shape.rs` P2 part |
| S3 | `lookup.rs` (OBB, table, `locate`, `locate_batch`, brute force) | `mesh_lookup.rs`, `mesh_frame.rs`, `mesh_parallel.rs` |
| S4 | `split.rs` and `from_grid` | `mesh_split.rs` |
| S5 | `tetgen.rs` | `mesh_tetgen.rs` |
| S6 | `quality.rs`; timing example; `measurements.md`; README and ROADMAP | `mesh_quality.rs`, SC-001, SC-002, SC-003, SC-007, `pytest`, `ruff` |

Each stage builds and passes the Rust gate of the project
(`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test --release`, and the same with `--features parallel`).

## Components and files

### C1 Mesh core (D1 to D4, D6, D7; stages S1, S2)

Files (all in `packages/loop_common_core/`):
- change `src/mesh/mod.rs`, `src/mesh/tetra.rs`, `src/mesh/p2.rs`
- create `src/mesh/error.rs`
- change `src/lib.rs` (re-export `mesh::{MeshError, TetraSupport, Order, Orientation, Location, Located, Faces, Obb, QualityReport, ElementQuality, NO_NEIGHBOUR, NO_ELEMENT, BARY_TOL}`)
- create `tests/mesh_core.rs`, `tests/mesh_shape.rs`, `tests/common/mod.rs` (PRNG, rotation helper, random mesh helper)
- create `tests/data/shape_p1.bin`, `tests/data/shape_p2.bin`
- change `Cargo.toml` (dev-dependency `serde_json`)

### C2 Lookup (D5, D11; stage S3)

Files:
- create `src/mesh/lookup.rs`
- change `src/mesh/tetra.rs` (calls into `lookup.rs`; `locate*`)
- create `tests/mesh_lookup.rs`, `tests/mesh_frame.rs`, `tests/mesh_parallel.rs`

### C3 Sources of meshes (D8, D9; stages S4, S5)

Files:
- create `src/mesh/split.rs`, `src/mesh/tetgen.rs`
- change `src/mesh/mod.rs` (`mod split; mod tetgen;` and re-exports `read_tetgen`, `read_tetgen_paths`, `TetgenSource`)
- create `tests/mesh_split.rs`, `tests/mesh_tetgen.rs`
- create `tests/data/split_reference.json`
- create `tests/data/tetgen/box.node`, `tests/data/tetgen/box.ele`, `tests/data/tetgen/box.neigh`, `tests/data/tetgen/README.md`

### C4 Quality, tools, measurement and docs (D10, D12; stages S0, S6)

Files:
- create `src/mesh/quality.rs`, `tests/mesh_quality.rs`
- create `examples/lookup_timing.rs`
- create `tools/export_mesh_reference.py`, `tools/measure_lookup_baseline.py`, `tools/convert_text_mesh_to_tetgen.py`
- create `specs/014-native-tetmesh/baseline.json`, `specs/014-native-tetmesh/measurements.md`
- change `packages/loop_common_core/README.md` (section "Tetrahedral mesh")
- change `ROADMAP.md`

## Requirement coverage

| Requirement | Covered by |
|---|---|
| FR-001 | D1 (`TetraSupport`, P1 and P2, `neighbours`, `Faces`), D4, D7; `mesh_core.rs` |
| FR-002 | D5 `locate`, `locate_batch`, `NO_ELEMENT`; `mesh_lookup.rs` |
| FR-003 | D5 (OBB, table, cell lists; no grid; no AABB tree); `mesh_lookup.rs` (thin grid, turned meshes) |
| FR-004 | D5 batch, D11; `mesh_parallel.rs` |
| FR-005 | D1 (private fields, no `&mut self`, `Send + Sync`); `mesh_core.rs` |
| FR-006 | D6 `shape`, `shape_gradients`, `bary_gradients`; `mesh_shape.rs` |
| FR-007 | D8 (files, optional neighbours, check), D7 and OP5/OP6 (node order), D3 step 5; `mesh_tetgen.rs`. The common crate has no generator dependency (SC-006). |
| FR-008 | D2, D3 steps 3 and 4; `mesh_core.rs`, `mesh_tetgen.rs` |
| FR-009 | D10 `quality`, `element_quality`; `mesh_quality.rs`; measured in `measurements.md` |
| FR-010 | D9 `from_grid`; D5 (no grid in the lookup); `mesh_split.rs` |
| FR-011 | No host dependency (Technical context); `std::fs` is used only in `read_tetgen_paths` and compiles for `wasm32-unknown-unknown`. The job of spec 013 builds the crate for that target (SC-006). |
| FR-012 | D6, OP9; `mesh_shape.rs`, `mesh_split.rs` |
| FR-013 | D1 frame rule, D5 step 1 (`to_local` once for each point); `mesh_frame.rs` |
| SC-001 | `examples/lookup_timing.rs`, `measure_lookup_baseline.py`, OP7, OP10; `measurements.md` |
| SC-002 | `examples/lookup_timing.rs` (turned mesh), D5 (OBB candidates 2 and 3); `measurements.md` |
| SC-003 | D10, OP2; `mesh_quality.rs`, `measurements.md`. GAP: the TetGen fixture does not exist yet (OP2). With the stand-in, SC-003 is not confirmed. |
| SC-004 | `mesh_lookup.rs` (10 meshes, 1 000 000 points, `locate_brute_force`) |
| SC-005 | D9, OP4; `mesh_split.rs` (5 grids). Note: neighbours are compared as sorted rows (OP4). |
| SC-006 | Spec 013 CI job (`wasm32-unknown-unknown` build and `cargo tree` check). This spec adds no dependency except optional `rayon` and the dev dependency `serde_json`. |
| SC-007 | D5 table build (one thread); `examples/lookup_timing.rs` (`build_s`); `measure_lookup_baseline.py`; `measurements.md` |
| SC-008 | D6, OP9; `mesh_shape.rs` with `shape_p1.bin`, `shape_p2.bin` |
| SC-009 | D5 batch, D11; `mesh_parallel.rs` |
| SC-010 | D1 frame rule; `mesh_frame.rs` |
| Edge cases | Point on face, edge, node: D5 step 4, `mesh_lookup.rs`. Hole: `mesh_lookup.rs`. Thin volume: `thin` grid. Small element: `mesh_lookup.rs`. Bad TetGen file: D2, D8, `mesh_tetgen.rs`. Non-finite point: D5 step 1. |

Gaps and notes:
- SC-003 cannot be confirmed until the maintainer supplies the TetGen files
  (OP2).
- The text of C-008 and of the Context in the spec says that the Python lookup
  is dense. The unstructured Python lookup is not dense now (OP7). The spec is
  not changed by this plan. The maintainer may want to correct the text.
- The target `5 %` of SC-001 may be easy or hard to meet; `measurements.md`
  records the result (C-007).

## Handover

Specs 015 and later plan against this section.

**Mesh (`loop_common_core::mesh`).** `TetraSupport` (name kept, OP1) with the
constructors `new`, `new_p2_from_p1`, `from_grid`; readers `read_tetgen`,
`read_tetgen_paths`, `TetgenSource`; `MeshError`; `Order`, `Orientation`,
`Location`, `Located`, `Faces { pairs, nodes, normals }`, `Obb`, `NO_NEIGHBOUR`,
`NO_ELEMENT`, `BARY_TOL`.

**Lookup.** `locate(world point) -> Option<Location>`, `locate_batch(&[f64]) ->
Located` (world coordinates, `3n` values; parallel with the feature `parallel`;
the same result for each thread count). A point on a shared face, edge or node
gets the lowest element index (C-006).

**Shape.** `shape(bary) -> [f64; 10]`, `shape_gradients(e, bary) -> [[f64; 3];
10]` and `bary_gradients(e) -> [[f64; 3]; 4]` are in the local frame. P2 node
order: 4 corners, then `[e23, e03, e01, e12, e13, e02]`. Spec 015 builds the
second derivative and the face quadrature itself (OP8). Spec 015 turns
gradients to world with `RigidTransform::vector_to_world`.

**Neighbours.** `neighbours(e)[i]` is across the face opposite local node `i`.
`Faces` has the order of Python `_init_face_table` (OP4).

**Quality.** `TetraSupport::quality() -> QualityReport`, and
`element_quality(corners) -> ElementQuality`.

**P2 numbering.** The split grid uses `FirstUse`; `new_p2_from_p1` and the
TetGen reader use `Sorted` (OP5).

**Removed from 013.** `Search`, the `search` field and `Option<Faces>`.
Spec 011 and the code that moves from the model crate MUST NOT use them (T001
checks with `git grep -n -w Search`).
