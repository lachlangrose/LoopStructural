# Feature spec: Native tetrahedral mesh with fast element lookup

**Feature**: `014-native-tetmesh` | **Created**: 2026-12-06 | **Status**: Draft

**Input**: LoopStructural builds its tetrahedral meshes by splitting a
structured grid into tetrahedra. The maintainer thinks that these
elements are badly conditioned. The maintainer wants a tetrahedral mesh
object in the native common crate (spec 013). It reads a mesh from TetGen
files (nodes, tetrahedra and neighbours). The structured split stays as an
option. The mesh finds the element of a point with an oriented bounding box
and a lookup table, and not with the structure of the grid. Kiridashi is
ignored in this spec (C-003).

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

- Spec 013 puts the shared objects in one common crate. The tetrahedral
  mesh is one of them. Spec 011 plans a `TetraSupport` inside the model
  core; spec 013 moves it to the common crate. This spec defines it.
- Python today (evidence only; the plan names the files;
  `packages/loop_common/src/loop_common/supports`):
  - The structured tetra support (770 lines) and the P2 structured support
    split a structured grid into tetrahedra (P1, and P2 with edge nodes).
  - The unstructured tetra support (659 lines) holds a mesh that a user
    gives.
  - The bounding-box module finds the element of a point: it puts the axis-aligned
    bounding box of each tetrahedron into the cells of a regular grid that
    has the axes of the world. The code checks overlap with array
    comparisons for every cell and every element. The Python lookup does
    not use an oriented box (checked in the code, 2026-12-06). The oriented
    box is new in this spec (C-001).
- The maintainer thinks that the elements of the split grid are poorly
  conditioned (long, thin elements). This is not measured. FR-009 asks for
  the measurement.
- A mesh that has good elements needs a mesh generator. This spec uses
  TetGen output. The maintainer's own tool kiridashi (`~/dev/kiridashi`)
  is ignored here. The maintainer notes that it may replace TetGen and give
  meshing inside the Rust core later. The mesh object takes nodes and
  elements from any source, so that change needs no change of this spec.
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

A user makes a mesh of a volume with TetGen (outside this spec), with a
maximum element size and a finer size near the data. TetGen writes the
files of nodes, tetrahedra and neighbours. The mesh object reads them and
reports the quality of the elements.

**Why this priority**: badly conditioned elements make the interpolation
equations worse, and this is the reason for the work.

**Independent test**: read the TetGen files for a test volume (a fixture
file set, made once with TetGen). Compare the quality with the split-grid
mesh of the same volume, and compare the interpolation result with the
golden cases of spec 008.

**Acceptance scenarios**:

1. **Given** the TetGen files of the test volume, **when** the mesh is
   read, **then** the smallest dihedral angle and the radius ratio meet the
   limits of the success criterion SC-003.
2. **Given** a TetGen mesh, **when** it is read, **then** each element
   has a positive volume, and a mesh with an inverted or empty element is
   rejected with an error that names the element.
3. **Given** a mesh with no neighbours file, **when** it is read, **then**
   the neighbours are made from the elements. **Given** a neighbours file
   that does not agree with the elements, **then** the mesh is rejected.
4. **Given** a mesh with a node that no element uses, **when** it is read,
   **then** it is rejected with an error that names the node.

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

- A point on a face, an edge or a node: the lookup gives the element
  with the lowest index, in each run and in each thread count
  (C-006). This can differ from Python on such points.
- A mesh with a gap or a hole inside the volume: a point in the gap has no
  element.
- A volume with a thickness of less than 1e-3 of its length: the lookup
  stays correct.
- An element with a volume of less than 1e-12 of the mesh volume: the lookup
  does not lose the element by a rounding error.
- A TetGen file that is cut short, has a bad count, or has a node index out
  of range: the read fails with an error that names the file and the line.
  It does not panic.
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
  MUST be safe to share between threads (SC-009).
- **FR-006** (story 1): The mesh MUST give the shape functions and the
  gradients of the shape functions of P1 and P2 elements at a point (SC-008).
  The interpolation methods use them.
- **FR-007** (story 2): The mesh MUST be read from files in the TetGen
  format: a nodes file, an elements file and a neighbours file. The
  neighbours file MAY be missing. When it is missing, the mesh MUST make the
  neighbours from the elements. When it is there, the mesh MUST check it
  against the elements and MUST reject a file that does not agree. The
  common crate MUST NOT depend on a mesh generator (C-003). The node order
  of P2 elements (10 nodes) MUST be the node order of the P2 support of
  Python (the plan checks this).
- **FR-008** (story 2): The mesh MUST reject an element with a volume that
  is zero or negative, and a node that no element uses, with an error that
  names the element or the node.
- **FR-009** (stories 2, 3): The mesh MUST report the condition of each
  element (smallest dihedral angle, radius ratio) and the minimum and the
  mean of the whole mesh. The plan measures the split-grid mesh of the
  test volume before it sets SC-003.
- **FR-010** (story 3): The common crate MUST make the split-grid mesh from
  a structured grid as an option, with the same nodes, elements and order as
  the Python support. After it is made, the mesh MUST be like any other mesh:
  the lookup MUST NOT use the grid.
- **FR-011**: The mesh MUST build for WebAssembly, with no host dependency
  in the common crate.
- **FR-012**: The mesh MUST give the same results in f64 as the Python
  support, for the same nodes and elements, to the tolerance of spec 008
  (SC-008).
- **FR-013** (story 1): The mesh MUST use the rigid transform of spec 005 to
  convert world points to the computational frame once, at the boundary
  (SC-010).

## Success criteria

- **SC-001**: The lookup of 500 000 points takes at most 5 % of the time of
  the Python lookup for the same mesh and points, on the reference
  computer, all threads. The plan measures the Python baseline first
  (median of 3 runs). The 5 % is a target that the plan confirms (C-007).
- **SC-002**: For the same mesh turned by 45 degrees about two axes, the
  lookup time is at most 1.2 × the time for the mesh that is parallel to
  the axes.
- **SC-003**: A TetGen mesh of the test volume has a
  smallest dihedral angle of at least 15 degrees and a mean radius ratio of
  at least 0.7. These numbers are targets that the plan confirms
  after FR-009 measures the split-grid mesh (C-007).
- **SC-004**: The lookup agrees with the brute-force check for 100 % of
  1 000 000 random points, on 10 meshes (split-grid and generated, turned
  and not turned).
- **SC-005**: The split-grid mesh equals the Python mesh for 5 grids: the
  element and neighbour indices are equal (0 differences) and the node
  coordinates differ by at most 1e-12 (relative).
- **SC-008**: Shape functions and gradients (FR-006) of P1 and P2 elements
  equal the Python values to the tolerance of spec 008 on 10 000 points.
- **SC-009**: The lookup of 1 000 000 points gives the same elements and
  barycentric coordinates with 1 thread and with 8 threads (0 differences).
- **SC-010**: For 10 000 points, a mesh that is moved by a rigid transform
  (FR-013) gives the same element and barycentric coordinates to 1e-9.
- **SC-006**: The crate builds for `wasm32-unknown-unknown` and `cargo tree`
  of the crate lists 0 of `pyo3`, `numpy` and `wasm-bindgen`.
- **SC-007**: The build of the lookup table for 1 000 000 elements takes at
  most 2 s, one thread, reference computer. This is a target that the plan confirms (C-007). The plan
  measures the build and the query of the Python lookup separately: the
  cause of a lookup that misses SC-001 can be the build (it compares every cell with every
  element) or the query.

## Out of scope

- The interpolation methods that use the mesh (PLI, P2): spec 015.
- Changing a mesh during a solve (refinement, remeshing).
- Two-dimensional meshes.
- Mesh file formats other than the TetGen files of FR-007.
- A tree of bounding boxes for the lookup. The plan adds one only if the
  table of FR-003 does not meet SC-001 on the test meshes.
- Python bindings, and any change to the public `GeologicalModel` API.
- Making meshes. This includes the use of kiridashi, and meshing inside the
  Rust core.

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
  dependency. The mesh reads the TetGen files of nodes, tetrahedra and
  neighbours. Ignore kiridashi in this spec. Kiridashi may replace TetGen
  and give meshing inside the Rust core later (spec 015, C-003).
- **C-004 Condition.** The maintainer thinks that the split-grid elements
  are poorly conditioned. FR-009 measures it before any target is set.
- **C-005 Later merge with kiridashi.** **Answer** (maintainer,
  2026-12-06): ignore kiridashi now. A later merge of kiridashi into
  LoopStructural is possible. The quality functions of this mesh are written
  in the common crate.
- **C-006 Tie rule.** **Answer** (maintainer, 2026-12-06): a point on a
  shared face, edge or node gets the element with the lowest index. This can
  differ from Python (the last matching element of the cell for the split
  grid). Results stay equal to Python (FR-012) for points that are not on a
  shared face, edge or node.
- **C-007 Measured targets.** **Answer** (maintainer, 2026-12-06): keep the
  numbers of SC-001, SC-003 and SC-007 as targets. The plan measures the
  baselines first. If the plan changes a number, it records the change and
  the reason in the plan.
- **C-008 Python lookup.** The Python lookup is a grid in the world axes
  (checked in the code, 2026-12-06). It has no oriented box. The baselines
  of SC-001, SC-002 and SC-007 use that lookup.
