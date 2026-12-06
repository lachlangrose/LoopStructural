# Feature spec: Native tetrahedral mesh with fast element lookup

**Feature**: `014-native-tetmesh` | **Created**: 2026-12-06 | **Status**: Draft

**Input**: LoopStructural builds its tetrahedral meshes by splitting a
structured grid into tetrahedra. The maintainer thinks that these
elements are badly conditioned. The maintainer wants a tetrahedral mesh
object in the native common crate (spec 013). It reads a mesh from files
(nodes, tetrahedra and neighbours, as TetGen writes them), so a generator
such as kiridashi (`~/dev/kiridashi`) can make the mesh. The structured
split stays as an option. The mesh finds the element of a point with an
oriented bounding box and a lookup table, and not with the structure of the
grid.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

- Spec 013 puts the shared objects in one common crate. The tetrahedral
  mesh is one of them. Spec 011 plans a `TetraSupport` inside the model
  core; spec 013 moves it to the common crate. This spec defines it.
- Python today (`packages/loop_common/src/loop_common/supports`):
  - `_3d_structured_tetra.py` (770 lines) and `_p2_structured_tetra.py`
    split a structured grid into tetrahedra (P1, and P2 with edge nodes).
  - `_3d_unstructured_tetra.py` (659 lines) holds a mesh that a user gives.
  - `_aabb.py` finds the element of a point: it puts the axis-aligned
    bounding box of each tetrahedron into the cells of a regular grid that
    has the axes of the world. The code checks overlap with array
    comparisons for every cell and every element.
- The maintainer thinks that the elements of the split grid are poorly
  conditioned (long, thin elements). This is not measured. FR-009 asks for
  the measurement.
- A mesh that has good elements needs a mesh generator. The maintainer
  proposes kiridashi (`~/dev/kiridashi`, a Rust workspace, licence MIT OR
  Apache-2.0, `publish = false`, edition 2021). Its crate `volmesh` has:
  - its own `TetMesh` (glam `DVec3` vertices, `[u32; 4]` tets, no
    orientation enforced, no element lookup: its spatial queries are brute
    force);
  - `grid_tet_mesh`, `box_start_mesh` and `given_start_mesh` (a start mesh
    from a grid, a box or the caller), and `isotropic_remesh` and
    `adapt_mesh` (a remesh to a size field);
  - quality functions (`tet_shape_quality`, the smallest and largest
    dihedral angle) and `shape_summary`;
  - `mesh_model`, which meshes a built geological model so that faults and
    horizons lie on element faces, through the `FieldOracle` interface.
    That is a mesh for output, not a support for interpolation.
  Its support for WebAssembly is not checked.
- The tet mesh of kiridashi and the tet mesh of this spec are two
  definitions of one object. Spec 013 asks for one definition (C-005).
- The native interpolation methods (the piecewise-linear method, PLI, and
  P2) use the mesh to give: the element of a point, the barycentric
  coordinates, the shape functions and their gradients, and the neighbour
  elements (for the edge-jump regularisation).
- Words used in this spec:
  - **tet mesh**: nodes, tetrahedral elements (4 nodes for P1; 10 nodes for
    P2), and the faces that elements share.
  - **element lookup**: finding the element that holds a point.
  - **oriented bounding box (OBB)**: the smallest box that holds the object
    and has axes that follow the object, not the world axes.
  - **condition of an element**: how close it is to a regular tetrahedron.
    Measures: the smallest dihedral angle and the radius ratio.

## User scenarios and tests

### User story 1: Find the element of a point fast (priority: P1)

An interpolation method evaluates a field at 500 000 points, or it needs the
element of each data point. The mesh gives the element and the barycentric
coordinates of each point, in parallel, with no host code.

**Why this priority**: every use of a mesh (build and evaluation) calls
the lookup. The Python lookup checks every cell against every element with dense
arrays.

**Independent test**: for 1 000 000 random points, the lookup gives the
same element as a check of every element (brute force), and the time is
within SC-001.

**Acceptance scenarios**:

1. **Given** a mesh and points inside it, **when** the lookup runs, **then**
   each point has the element that holds it, and its barycentric
   coordinates are in the range from -1e-9 to 1 + 1e-9.
2. **Given** points outside the mesh, **when** the lookup runs, **then**
   each such point has no element (not an element that is near).
3. **Given** a mesh in a volume that is turned and long (not parallel to
   the world axes), **when** the lookup runs, **then** the time meets the
   limit of the success criterion SC-002.

### User story 2: A well-conditioned mesh for a volume (priority: P1)

A user makes a mesh of a volume with a mesh generator (kiridashi or
TetGen), with a maximum element size and a finer size near the data. The
generator writes the files of nodes, tetrahedra and neighbours. The mesh
object reads them and reports the quality of the elements.

**Why this priority**: badly conditioned elements make the interpolation
equations worse, and this is the reason for the work.

**Independent test**: make a mesh for the claudius volume with the
generator. Compare the quality with the split-grid mesh of the same volume,
and compare the interpolation result with the golden cases of spec 008.

**Acceptance scenarios**:

1. **Given** a volume and a size, **when** the generator makes a mesh,
   **then** the smallest dihedral angle and the radius ratio meet SC-003.
2. **Given** a generated mesh, **when** it is read, **then** each element
   has a positive volume, and a mesh with an inverted or empty element is
   rejected with an error that names the element.

### User story 3: Keep the split-grid mesh (priority: P2)

A user, or a test of spec 008, needs the same mesh as today so that the
results can be compared with the Python results.

**Why this priority**: a new mesh changes every result. A comparison needs
the same mesh first.

**Independent test**: the split-grid mesh from this spec has the same nodes
and elements as the Python mesh for the same grid.

**Acceptance scenarios**:

1. **Given** a structured grid, **when** the split-grid mesh is made, **then**
   its nodes, elements and neighbours equal those of Python.
2. **Given** that mesh, **when** the quality report runs, **then** it
   gives the numbers of FR-009.

### Edge cases

- A point on a face, an edge or a node: the lookup gives one element, the
  same one in each run and in each thread count.
- A mesh with a gap or a hole inside the volume: a point in the gap has no
  element.
- A volume with a thickness of less than 1e-3 of its length, or an element
  with a volume of less than 1e-12 of the mesh volume: the lookup stays correct (no
  loss of the element by a rounding error).
- A mesh that the generator cannot make for the volume: the generator
  error is given to the user with the volume and the size.
- Non-finite point coordinates: no element, no panic.

## Requirements

### Functional requirements

- **FR-001** (stories 1, 2, 3): The common crate MUST define a tet mesh
  with nodes, P1 elements (4 nodes) and P2 elements (10 nodes), the shared
  faces, and the neighbour element of each face. P2 is in this spec (C-002).
- **FR-002** (story 1): The mesh MUST give, for a batch of points, the
  element of each point and its barycentric coordinates, and MUST give no
  element for a point that is outside.
- **FR-003** (story 1): The element lookup MUST use one oriented bounding
  box of the mesh, a regular lookup table of cells in the axes of that box,
  and for each cell the list of the elements that overlap it (C-001). The
  lookup MUST NOT use the structure of a grid, so that it works for any
  mesh. An axis-aligned bounding-box tree is not part of this spec.
- **FR-004** (story 1): The lookup of a batch MUST run in parallel when the
  `parallel` feature is on, and MUST give the same result for each thread
  count.
- **FR-005** (story 1): The mesh MUST be read-only after it is built, and
  MUST be safe to share between threads.
- **FR-006** (story 1): The mesh MUST give the shape functions and the
  gradients of the shape functions of P1 and P2 elements at a point. The
  interpolation methods use them.
- **FR-007** (story 2): The mesh MUST be read from files in the TetGen
  format: a nodes file, an elements file and a neighbours file. The
  neighbours file MAY be missing. When it is missing, the mesh MUST make the
  neighbours from the elements. When it is there, the mesh MUST check it
  against the elements and MUST reject a file that does not agree. The
  common crate MUST NOT depend on a mesh generator (C-003). The plan MUST
  check the node order of P2 elements (10 nodes) against the P2 support of
  Python.
- **FR-008** (story 2): The mesh MUST reject an element with a volume that
  is zero or negative, and a node that no element uses, with an error that
  names the element or the node.
- **FR-009** (stories 2, 3): The mesh MUST report the condition of each
  element (smallest dihedral angle, radius ratio) and the minimum and the
  mean of the whole mesh. The plan MUST measure the split-grid mesh of the
  claudius case before it sets SC-003.
- **FR-010** (story 3): The common crate MUST make the split-grid mesh from
  a structured grid as an option, with the same nodes, elements and order as
  the Python support. After it is made, the mesh MUST be like any other mesh:
  the lookup MUST NOT use the grid.
- **FR-011**: The mesh MUST build for WebAssembly, with no host dependency
  in the common crate.
- **FR-012**: The mesh MUST give the same results in f64 as the Python
  support, for the same nodes and elements, to the tolerance of spec 008.
- **FR-013** (story 1): The mesh MUST use the rigid transform of spec 005 to
  convert world points to the computational frame once, at the boundary.
- **FR-014** (story 2): The conversion between the mesh of kiridashi and the
  mesh of the common crate (C-005) MUST keep the nodes, the elements and the order,
  MUST make the orientation of each element positive, and MUST be tested in
  both directions.

## Success criteria

- **SC-001**: The lookup of 500 000 points takes at most 5 % of the time of
  the Python lookup for the same mesh and points, on the reference
  computer, all threads. [NEEDS CLARIFICATION: the plan measures the Python
  baseline first (median of 3 runs); the 5 % is a proposal.]
- **SC-002**: For the same mesh turned by 45 degrees about two axes, the
  lookup time is at most 1.2 × the time for the mesh that is parallel to
  the axes.
- **SC-003**: A mesh that a generator makes for the claudius volume has a
  smallest dihedral angle of at least 15 degrees and a mean radius ratio of
  at least 0.7. [NEEDS CLARIFICATION: these numbers are proposals. The plan
  sets them after FR-009 measures the split-grid mesh.]
- **SC-004**: The lookup agrees with the brute-force check for 100 % of
  1 000 000 random points, on 10 meshes (split-grid and generated, turned
  and not turned).
- **SC-005**: The split-grid mesh equals the Python mesh in nodes, elements
  and neighbours for 5 grids.
- **SC-006**: The crate builds for `wasm32-unknown-unknown` and `cargo tree`
  of the crate lists 0 of `pyo3`, `numpy` and `wasm-bindgen`.
- **SC-007**: The build of the lookup table for 1 000 000 elements takes at
  most 2 s, one thread, reference computer. [NEEDS CLARIFICATION: this is a
  proposal; the plan measures the build and the query of the Python lookup
  separately. The maintainer thinks that the present lookup is slower than
  needed; the cause can be the build (it compares every cell with every element) or the
  query.]

## Out of scope

- The interpolation methods that use the mesh (PLI, P2): spec 015.
- Changing a mesh during a solve (refinement, remeshing).
- Two-dimensional meshes.
- Mesh file formats other than the TetGen files of FR-007.
- A tree of bounding boxes for the lookup. The plan adds one only if the
  table of FR-003 does not meet SC-001 on the test meshes.
- Making the generator crate (kiridashi) itself.
- A mesh of a built model with faults and horizons on element faces
  (`mesh_model` of kiridashi). This is an output mesh. A later spec can
  implement its `FieldOracle` on the native model, with the evaluators of
  spec 013.

## Clarifications

- **C-001 Object-aligned box.** **Answer** (maintainer, 2026-12-06):
  LoopStructural uses an oriented box with a lookup table. It works well,
  but the maintainer thinks it may be slower than needed. A tree of
  axis-aligned boxes is heavy, and the maintainer thinks it is not needed
  for fairly simple mesh shapes. Keep the oriented box
  with a lookup table. Measure the build and the query separately (SC-007).
- **C-002 P2.** **Answer** (maintainer, 2026-12-06): P2 stays; its
  interpolation is not difficult. The mesh holds P2 elements.
- **C-003 Generator.** **Answer** (maintainer, 2026-12-06): no crate
  dependency. The mesh reads the files of nodes, tetrahedra and neighbours
  (for example the TetGen output). Facts from the kiridashi code
  (2026-12-06) are in Context. Check of the code (2026-12-06): the crate `volmesh-io` of kiridashi
  reads the TetGen `.node` and `.ele` files and writes VTU files. It does not
  write TetGen files and has no neighbours file. [NEEDS CLARIFICATION: add a
  TetGen writer to kiridashi, or read the VTU file here? The recommendation
  is the TetGen writer: the TetGen format is the one format that both
  tools share.]
- **C-004 Condition.** The maintainer thinks that the split-grid elements
  are poorly conditioned. FR-009 measures it before any target is set.
- **C-005 One mesh type.** **Answer** (maintainer, 2026-12-06): keep two
  types for now (the common mesh, and the mesh of kiridashi), with a tested
  conversion (FR-014). Merging kiridashi into LoopStructural is a possible
  later step. Default (the maintainer can change it): the common mesh
  writes its own quality functions and tests them against kiridashi.
