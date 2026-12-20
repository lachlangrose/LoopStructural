# Feature spec: Surfaces and block model from the Rust engine

**Feature**: `027-native-surfaces-block-model` | **Created**: 2026-12-10 | **Status**: Draft

**Input**: The step after the feature steps of the Rust-only modelling workflow:
make stratigraphic surfaces, fault surfaces, isosurfaces and a block model of
unit ids from a built model, and write them to a file, with no Python.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

These facts are from the branch `feat/024-native-splay-fault` (specs 016 to
024 and 029).

- The engine gives values of one feature, unit ids and fault displacement at
  points that the caller supplies (specs 017 to 024). It makes no surface, no
  grid of points and no block model. It writes no geometry file.
- The engine can force the hanging wall or the foot wall of each fault when it
  evaluates a faulted feature.
- A cut is a region of the feature (an unconformity, a fault sign or an abut).
  Outside its regions, the feature has no value.
- Fault coordinate 0 has no value outside the fault frame support. Past a
  fault tip, inside the support, it still has a sign, but the displacement is
  about 0.
- No Rust package has code that makes a surface from a field.
- Python makes all surfaces today:
  - An isosurface of a feature: Python evaluates the feature at the nodes of a
    regular grid on the model box, and uses the marching cubes method of
    scikit-image on these values. The grid has the node counts of the box
    (`nsteps`, default 50 x 50 x 25). Python evaluates the grid one time for
    all the values of a feature.
  - Python leaves out the grid cells where the field has no value. Thus a
    surface ends within one cell of a cut, of an unconformity or of the edge of
    a fault support.
  - Each surface has its vertices in world coordinates, its triangles, a normal
    at each vertex, the value at each vertex, a name and, for a unit, a colour.
  - With no value given, Python uses the mean of the smallest and the largest
    value. With a count `n`, it uses `n` values evenly spaced between the
    smallest and the largest value, with 5 % of the range removed at each end.
  - A value that gives no surface gives a warning in the log, and Python gives
    no surface for it.
  - Stratigraphic surfaces: one surface at the base (default) or at the top of
    each unit, on the group function of the group of the unit, with the name
    and the colour of the unit.
  - Fault surfaces: the value 0 of the first coordinate of each fault frame.
    The fault field has no value outside the support of the fault frame. Python
    does not clip the surface to the fault ellipsoid.
  - Block model: Python evaluates the unit ids at the cell centres of the box.
    The grid has one cell less than the node count on each axis. Python gives
    the grid and the table of unit ids.
  - Files: a surface can be saved as VTK, OBJ, GOCAD TSurf, geoh5, JSON, CSV
    and pickle, and a model as OMF or geoh5. Some formats need optional Python
    packages (`pyevtk`, `geoh5py`, `omf`).
- A surface of a faulted feature crosses the fault: the marching cubes join
  the two sides of the fault with triangles inside the cells that the fault
  cuts. Python has this defect.
- `loop_link` (spec 006) sends a surface to the viewer as vertices, triangles,
  vertex properties and cell properties, and a block model as the origin, the
  cell size, the cell counts and the cell properties in x-fastest order. It
  reads them from the Python surface and grid objects today.
- The WASM package gives only the interpolation solve. It has no model and no
  surface. This spec does not change it.
- The golden cases store, for each surface, 2000 sample points of the Python
  surface, and the unit ids on a grid of 100 x 100 x 50 nodes. Spec 008 set the
  tolerance of a surface distance to 1e-3 times the box size. The 2000 samples
  are about 0.02 times the box apart.
- The `loop3d` live-link protocol has a surface (vertices in `f32` or `f64`,
  triangles as `u32` indices) and a block model (origin, cell sizes, cell
  counts, no rotation). Data arrays belong to a vertex, a cell or the whole
  object. Integer data can have a value map of names and 8-bit RGBA colours.
  The protocol has no normals role.
- The `loop3d` viewer has a file IO package with no dependency on its other
  packages. It reads VTK poly data and image data into point and cell arrays
  of `f64` or `i64` values. It ignores VTK field data and refuses a rotated
  image grid. It writes only unstructured grids.
- Words used in this spec, with those of specs 016 to 024:
  - **isosurface**: the surface where a feature has one given value.
  - **stratigraphic surface**: the isosurface of a group function at the base
    or the top of a unit.
  - **fault surface**: the isosurface of value 0 of the first coordinate of a
    fault frame.
  - **block model**: a regular grid of cells, with the unit id of each cell.
  - **surface grid**: the regular grid of nodes on which the engine evaluates
    a feature to make its surfaces.
  - **grid cell size**: the largest step of the surface grid on the 3 axes.
  - **fault block**: one side of each fault that acts on a feature.
  - **crossed cell**: a cell of the surface grid that a fault surface or a cut
    surface crosses.
  - **crosses a fault**: a triangle crosses a fault when, inside the support of
    the fault frame, its vertices have values of fault coordinate 0 of opposite
    sign, each farther from 0 than the side epsilon of the model.
  - **Hausdorff distance**: the largest distance from a point of one surface to
    the nearest point of the other surface, in the two directions.

## Decisions before this spec

- The ROADMAP puts surfaces and block model export after the feature steps,
  and before a Python object and a command line on the engine (spec 028).
- The engine reads recipe version 3 only (spec 020). The Python references
  come from the version 2 recipes.
- A stale feature that was built gives the values of the last good snapshot
  until an update succeeds (spec 017).
- A change of one part of a model must not make it necessary to build the
  whole model again (ROADMAP).
- This spec is built now, with the partial result of FR-012. Each later
  feature spec (025, 026) adds its surfaces with no change to this spec.
- The common IO package (FR-010) is shared with the `loop3d` viewer. The
  ROADMAP MUST record this decision before the plan starts (constitution:
  the ROADMAP is the source of truth for decisions).

## User and ownership

This spec serves a Rust application that links the engine, and spec 028, which
puts the Python object and the command line on top of it. `loop_link` gets the
surfaces and the block model through a later spec.

The engine owns the surface grid, the surfaces, the block model and the file
export. The engine does not keep surfaces: it makes them when the caller asks.

## User scenarios and tests

### User story 1: Make the stratigraphic surfaces of a model (priority: P1)

A user builds a model and asks for the stratigraphic surfaces. The engine gives
one surface for each unit boundary, with the name and the colour of the unit.

**Why this priority**: the unit surfaces are the main result of a model.

**Independent test**: build `an_flat_layers` and compare the depth of each
surface with the known depth.

**Acceptance scenarios**:

1. **Given** a built model, **when** the user asks for the stratigraphic
   surfaces, **then** the engine gives one surface at the base of each unit,
   in the order of Python, with the unit name, the unit colour and the value.
2. **Given** a built model, **when** the user asks for the tops, **then** each
   surface is at the top of its unit.
3. **Given** a list of unit names, **when** the user asks for their surfaces,
   **then** the engine gives the surfaces of these units only.
4. **Given** a group that an unconformity cuts, **when** the user asks for its
   surfaces, **then** each surface ends at the cut, as in Python.
5. **Given** a request for surfaces, **when** the engine makes them, **then** no
   solve runs.

### User story 2: Make the fault surfaces (priority: P1)

A user asks for the surface of each fault.

**Why this priority**: the faults are the second main result of a model.

**Independent test**: build `an_fault_throw` and compare the fault surface with
the known fault plane.

**Acceptance scenarios**:

1. **Given** a built model with faults, **when** the user asks for the fault
   surfaces, **then** the engine gives one surface for each fault, with the
   name of the fault.
2. **Given** a fault, **when** its surface is made, **then** the surface ends at
   the extent of the fault, as decided in FR-005.
3. **Given** a fault that an unconformity cuts, **when** its surface is made,
   **then** the surface ends at the cut.

### User story 3: Make an isosurface of any feature (priority: P2)

A user asks for the surfaces of one feature at given values.

**Why this priority**: users look at the field of a feature at values that are
not unit boundaries.

**Independent test**: an isosurface of `an_dipping_plane` at 3 values, compared
with the known planes.

**Acceptance scenarios**:

1. **Given** a built feature and a list of values, **when** the user asks for
   its surfaces, **then** the engine gives one surface for each value that the
   field has.
2. **Given** no value, or a count of values, **when** the user asks for
   surfaces, **then** the engine chooses the values as Python does.
3. **Given** a value outside the range of the field, **when** the user asks for
   its surface, **then** the result has no surface for it, and the report names
   the feature and the value.
4. **Given** node counts from the caller, **when** the user asks for surfaces,
   **then** the engine uses a surface grid with these counts on the model box.

### User story 4: Make a block model (priority: P1)

A user asks for the unit id of each cell of a regular grid.

**Why this priority**: the block model is the input of volume and resource
calculations.

**Independent test**: the block model of `ex_basic_4_multiple_groups` against
the unit ids of Python at the same cell centres.

**Acceptance scenarios**:

1. **Given** a built model, **when** the user asks for the block model,
   **then** the engine gives the grid origin, the cell size, the cell counts,
   the unit id of each cell in x-fastest order, and the table of unit ids with
   the unit name, the group and the colour.
2. **Given** cell counts from the caller, **when** the user asks for the block
   model, **then** the grid has these counts on the model box.
3. **Given** a list of features, **when** the user asks for the block model,
   **then** each cell also has the value of each of these features.
4. **Given** a request for the fault displacement, **when** the user asks for
   the block model, **then** each cell also has the fault displacement.

### User story 5: Export to a file (priority: P2)

A user writes the surfaces and the block model to files that other programs
read.

**Why this priority**: a Rust application with no Python must give its results
to other tools.

**Independent test**: write the surfaces and the block model of
`an_erosional_unconformity`, read them with a second reader, and compare.

**Acceptance scenarios**:

1. **Given** surfaces and a block model, **when** the user exports them,
   **then** the engine writes them in the formats of FR-010.
2. **Given** an exported file, **when** a reader of that format opens it,
   **then** it has the same vertices, triangles, cells and properties.

### User story 6: Surfaces after an edit (priority: P3)

A user edits a built model and asks again for the surfaces of the features that
the edit changed.

**Why this priority**: an application must refresh only what changed.

**Independent test**: in a model with 2 independent foliations, edit one and
ask for its surfaces only.

**Acceptance scenarios**:

1. **Given** an update report, **when** the user asks for the surfaces of the
   features that the update built, **then** the engine evaluates only these
   features.
2. **Given** a model with pending edits, **when** the user asks for surfaces,
   **then** the engine uses the last good snapshot and the result names the
   stale features.

### Edge cases

- A feature with no value on all the nodes of the surface grid gives no surface,
  and the report names the feature.
- A value that is equal to a node value gives one surface with no duplicate
  vertices.
- A unit boundary value outside the range of its group function gives no
  surface, and the report names the unit. The lowest unit has no base when the
  basement has no boundary value; the report names it.
- A surface grid with fewer than 2 nodes on one axis gives an error.
- A blocked feature, or a feature that is not built: a request for this
  feature gives an error that names it. A request for all surfaces gives the
  surfaces of the other features and names the blocked features (FR-012).
- A model with no group: the block model has the unit ids of the unit lookup
  (spec 020) and the stratigraphic surfaces are empty.
- A point of the block model outside the box has id -1, as in the unit lookup.
- An external feature (a callback): the engine makes its surfaces from the
  values that the callback gives.
- A model box with a local rotation: the surface grid and the block model use
  the grid of Python for the same box.
  The block model of a rotated box is in the local frame of the box, and the
  result gives the rotation and the origin of that frame as a separate
  transform. A surface stays in world coordinates.

## Requirements

### Functional requirements

- **FR-001** (story 3): The engine MUST make the isosurfaces of a built feature
  at the values that the caller gives, from the feature values at the nodes of
  a surface grid. For each feature, it MUST evaluate all the nodes of the grid
  one time for all its values. The only other evaluations are the forced-side
  and uncut values at the nodes of the crossed cells (FR-006).
- **FR-002** (story 3): The default surface grid MUST be the grid of Python:
  the node counts of the model box, from its origin to its maximum. The caller
  MUST be able to give other node counts.
- **FR-003** (story 3): Each surface MUST have: its vertices in world
  coordinates, its triangles, a normal at each vertex with the direction
  convention of Python, the value, the name of the feature and its own name.
  The surfaces of units MUST also have the unit name and the colour.
- **FR-004** (story 1): The engine MUST make the stratigraphic surfaces of the
  units at their base (default) or at their top, from the boundary values of
  the history (spec 020), on the group function of each unit. The caller MUST be
  able to choose the units.
- **FR-005** (story 2): The engine MUST make the fault surface of each fault
  that it built, at the value 0 of the first frame coordinate.
  The surface ends at the edge of the fault frame
  support, as in Python. It is not clipped to the fault ellipsoid.
- **FR-006** (stories 1 and 2): A surface of a feature that has a cut, or of
  a fault with a cut, MUST end exactly at the cut surface and at each fault.
  - For a faulted feature, the engine MUST make a separate surface for each
    fault block, with the values of that block only, and then clip each part
    to its block.
  - The engine MUST compute the forced-side values, and the values with the
    cut ignored, only at the nodes of the crossed cells. It then clips the
    surface to the cut surface.
  - The engine MUST split a surface only where the fault surface of FR-005
    exists. Outside it, the parts MUST join with no gap.
    The split follows the FR-005 fault surface to the edge of the fault
    support, and the parts join past it.
  - A triangle MUST NOT cross a fault or a cut.
  This differs from Python, whose surfaces end within one cell of a cut and
  cross the fault cells.
  The end of a faulted fault (spec 022), of an abutting fault (spec 023) and
  of a splay at its junction (spec 024) are cuts that end exactly. A faulted
  fault is split at the cutting fault, with each part made from its fault
  block. An abutting fault and a splay end on the kept side of the abutted or
  main fault.
- **FR-007** (story 3): With no value, or with a count of values, the engine
  MUST choose the values as Python does (Context).
- **FR-008** (story 4): The engine MUST make a block model on the cell centres
  of the model box, with one cell less than the node count on each axis, as in
  Python. The caller MUST be able to give the cell counts. The block model MUST
  have the origin, the cell size, the cell counts, the unit id of each cell in
  x-fastest order, and the table of unit ids with the unit name, the group and
  the colour. Each colour MUST be an 8-bit RGBA value, made from the Python
  colour, with alpha 255.
- **FR-009** (story 4): The caller MUST be able to add to the block model the
  value of named features at each cell, and the fault displacement.
- **FR-010** (story 5): The engine MUST hold the surfaces and the block model
  in one common data structure, in the shape of the `loop3d` live-link objects:
  - a surface: world vertices in f64, triangles, vertex properties and cell
    properties;
  - a block model: origin, cell size, cell counts and cell properties in
    x-fastest order;
  - for each object: its name, and properties of the whole object (the value,
    the feature name, the unit name, the colour);
  - for an integer property: an optional value map of names and 8-bit RGBA
    colours (the table of unit ids);
  - the normals of a surface as one vertex property with 3 components.
- **FR-018** (story 5): The data structure and the file writers MUST be in a
  common IO package with no dependency on the engine or on the viewer, so that
  the `loop3d` viewer can use it.
  The engine makes a new IO package now, with the same array shape as the file
  IO package of the `loop3d` viewer. When the viewer moves into this
  repository, the new package merges into the viewer package as a move, not a
  rewrite, and the VTK reader of the viewer package becomes the second reader
  of story 5 and SC-009.
- **FR-019** (story 5): The engine MUST write the surfaces and the block model
  to files. The first writer is VTK XML: surfaces as poly data, the block model
  as image data. Other formats are later writers on the same interface.
  VTK XML holds no value map, no colour and no object name. The writer writes
  the integer ids only, and gives one warning that names the data it left
  out.
- **FR-011** (story 1): A request for surfaces or for a block model MUST NOT
  solve, and MUST NOT change the model.
- **FR-012** (story 1): A request for one feature that is blocked or not built
  MUST give an error that names it. A request for all the surfaces MUST give the
  surfaces of the features that the engine built, and name each feature that it
  left out and the reason.
- **FR-013** (story 6): Surfaces and a block model of a model with pending edits
  MUST come from the last good snapshot, and the result MUST name the stale
  features.
- **FR-014** (story 3): For the same model, the same request and the same
  settings, the result MUST be identical, bit for bit, for each thread count.
  The order of the surfaces, of the vertices and of the triangles MUST be fixed.
- **FR-015** (story 3): A value that gives no surface MUST give no surface and a
  report entry that names the feature and the value. It MUST NOT give an error.
- **FR-016** (story 1): The Rust path MUST NOT need Python.
- **FR-017** (story 3): The surfaces MUST agree with the surfaces of Python as
  stated in SC-001 and SC-002.
  "Agree" means the same geometry within the
  Hausdorff distance of SC-001 and SC-002. The vertices and the triangles can
  differ.

## Success criteria

- **SC-001**: With the same feature values on the same surface grid (fields
  that Python solved, loaded into the engine), for each surface of the golden
  cases of SC-002: the Hausdorff distance to the Python surface is at most 1e-6
  times the largest box side, for the vertices farther than 2 grid cell sizes
  from a cut or a fault. The vertices and the triangles can differ.
- **SC-002**: For `an_flat_layers`, `an_dipping_plane`,
  `an_erosional_unconformity`, `ex_basic_4_multiple_groups`,
  `ex_basic_5_using_stratigraphic_column`, `an_fault_throw`, `an_fault_tip`,
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a` to
  `d`, `ex_advanced_1_map_with_faults`, `ex_fault_1_fault_only`,
  `ex_fault_2_fault_network` and `an_fault_splay`, built from the recipe by the
  engine: each stratigraphic and fault surface has a Hausdorff distance to the
  Python surface of at most 1e-3 times the largest box side (spec 008), for the
  vertices farther than 2 grid cell sizes from a cut or a fault.
- For SC-001 and SC-002, the distance to a cut or a fault is measured to the
  cut and fault surfaces of the engine.
  The reference for SC-001 and SC-002 is new golden data: the full Python
  surface mesh of each surface of the two criteria, made on the same surface
  grid. The Hausdorff distance is measured in the two directions.
- **SC-003**: For `an_flat_layers`, each vertex of each stratigraphic surface is
  at most 1e-3 times the largest box side from the known depth. For
  `an_fault_throw`, each vertex of the fault surface is at most 1e-3 times the
  largest box side from the known fault plane.
- **SC-004**: For the cases of SC-002, the block model on 100 x 100 x 50 cells
  has the unit id of Python at the same cell centres (new reference data,
  because the golden ids are at grid nodes) for 100 % of the cells farther than 1e-3 times the
  largest box side from a unit boundary, a cut or a fault, and for at least
  99.5 % of all the cells.
- **SC-005**: Two runs of the same request with 1 thread and with 8 threads give
  identical results, bit for bit, for 3 cases of SC-002.
- **SC-006**: On 1 thread, with given feature values on a grid of 1,000,000
  nodes, the engine makes 1 isosurface in at most 0.2 s on the test machine of
  the plan.
- **SC-007**: On the same machine, the engine makes all the stratigraphic and
  fault surfaces of `ex_advanced_1_map_with_faults` on a grid of 100 x 100 x 50
  nodes in at most 50 % of the Python time, with 1 thread for both.
- **SC-008**: The block model of 500,000 cells takes at most 1.05 times the time
  of the unit lookup at the same 500,000 points.
- **SC-009**: For the VTK XML writer, a write and a read of 3 cases of SC-002
  give the same vertices, triangles, cells and vertex and cell properties,
  with each coordinate within 1e-9 times the largest box side. The write
  gives 1 warning that names the value map, the colours and the names that it
  left out (FR-019).
- **SC-010**: A request for surfaces or for a block model gives 0 solves.
- **SC-011**: Each edge case has at least 1 test with a stated expected result.
- **SC-012**: `an_erosional_unconformity` goes from the recipe to exported
  surfaces and a block model with 0 Python calls.
- **SC-013**: For `an_fault_throw`, `an_fault_tip`,
  `ex_basic_6_unconformities_and_faults` and `an_erosional_unconformity`:
  0 triangles cross a fault or a cut; each vertex is within 1e-6 times the
  largest box side of its kept side; each boundary vertex next to a cut or a
  fault is within 1e-6 times the largest box side of the cut or fault surface;
  and past the tip of `an_fault_tip` the surface has 0 gaps.
- **SC-014**: The common IO package builds and its tests pass with 0
  dependencies on the engine and the viewer packages.

## Risks

- The engine solves fields that differ a little from those of Python (specs
  010 and 011). SC-002 measures the sum of the two differences: the solve and
  the surface.
- The exact cut (FR-006) has no Python reference. SC-013 checks it, and the
  parity of SC-001 and SC-002 leaves out the vertices within 2 grid cells of a
  cut or a fault.
- The common IO package is made for the `loop3d` viewer too. A change of the
  live-link object shape needs a change of the package.
- Some golden cases give no gradient at some points of the fault edge (spec
  008). A surface vertex there can have no normal.
- The direction convention of the normals and the order of the stratigraphic
  surfaces come from a read of the Python code. No run has confirmed them.
- The time limits of SC-006 and SC-007 depend on the test machine. The plan
  MUST name it.
- Today 390 of 464829 unit ids of `ex_advanced_1_map_with_faults` differ from
  Python (OP8, known). SC-004 can fail for this case for that reason.

## Out of scope

- Surfaces of folds and of domain faults. Each feature spec (specs 025 and
  026) makes its features evaluate, and this spec then gives their surfaces.
- Writers other than VTK XML (OMF, GOCAD, geoh5, OBJ): later writers on the
  same interface.
- A clip of a fault surface to the fault ellipsoid.
- `regions` entries (spec 026).
- Surfaces on a mesh that is not a regular grid, and adaptive grids.
- A cache of surfaces in the model.
- The Python object and the command line (spec 028), and the `loop_link` adapter
  (a later spec).
- Surfaces in the WASM package.
- A change of the recipe format or of the Python `GeologicalModel`.
- The export of the data points of a model.

## Dependencies

- Spec 019 (faults): the fault surfaces and the surfaces of faulted features.
- Specs 021 to 024 (mesh fault frames, faulted faults, abutting faults,
  splays): the surfaces of these faults and of the features that they fault.
- A ROADMAP entry for the common IO package shared with the `loop3d` viewer
  (FR-018), before the plan starts.
- Spec 020 (geological history): the units, the groups, the boundary values,
  the colours and the unit ids.
- Specs 017 and 018 through these specs.
- Spec 028 depends on this spec.
- Build order: on the branch of spec 024, after 024; independent of specs 025
  and 026.

## Clarifications

Session 2026-12-17 (maintainer, gap mode):

- Q: Where does a fault surface end? A: At the edge of the fault frame
  support, as in Python (FR-005).
- Q: How does a surface end at a cut or a fault? A: Exactly. A faulted surface
  is made on each side with that side's values, then clipped (FR-006). Parity
  with Python leaves out the vertices within 2 grid cells of a cut or a fault,
  and a separate criterion checks the cut (SC-013).
- Q: Which formats? A: One common data structure in the shape of the `loop3d`
  live-link objects, in a common IO package that the `loop3d` viewer can use
  (the viewer moves into the same repository soon). The first writer is VTK XML
  (FR-010).
- Q: Now or later? A: Now, with partial results (FR-012).
- Q: What is "agree"? A: The same geometry within the Hausdorff distance; the
  vertices and triangles can differ (FR-017).
- Managing session: build on the branch of spec 024, after 024; VTK XML as the
  first writer, because the viewer reads it today.

Session 2026-12-17 (maintainer, after review):

- Q (FR-006): Where does the split end at a fault tip? A: It follows the
  fault surface to the edge of the fault support; the parts join past it.
- Q (FR-006): Are the ends of faulted, abutting and splay faults cuts? A: Yes,
  all 3 end exactly.
- Q (rotated box): How is a rotated block model given? A: In the local frame
  of the box, with a separate transform.
- Q (FR-018): Extend the viewer IO package or make a new one? A: A new package
  now with the same array shape; it merges into the viewer package when the
  viewer moves into this repository.
- Q (FR-019): What does the VTK XML writer do with the value map? A: It drops
  the value map, the colours and the names, with one warning.
- Q (SC-001, SC-002): What is the parity reference? A: New golden data with
  the full Python surface meshes, measured in the two directions.
