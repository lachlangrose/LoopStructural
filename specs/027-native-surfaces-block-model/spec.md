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

These facts are from the branch `feat/019-native-fault`.

- The engine gives values of one feature, unit ids and fault displacement at
  points that the caller supplies (specs 017 to 019). It makes no surface, no
  grid of points and no block model. It writes no geometry file.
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
  tolerance of a surface distance to 1e-3 times the box size.
- Words used in this spec, with those of specs 016 to 020:
  - **isosurface**: the surface where a feature has one given value.
  - **stratigraphic surface**: the isosurface of a group function at the base
    or the top of a unit.
  - **fault surface**: the isosurface of value 0 of the first coordinate of a
    fault frame.
  - **block model**: a regular grid of cells, with the unit id of each cell.
  - **surface grid**: the regular grid of nodes on which the engine evaluates
    a feature to make its surfaces.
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

## User and ownership

This spec serves a Rust application that links the engine, and spec 028, which
puts the Python object and the command line on top of it. `loop_link` gets the
surfaces and the block model through spec 028.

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

## Requirements

### Functional requirements

- **FR-001** (story 3): The engine MUST make the isosurfaces of a built feature
  at the values that the caller gives, from the feature values at the nodes of
  a surface grid. For each feature, it MUST evaluate the grid one time for all
  its values.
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
  [NEEDS CLARIFICATION: Where does a fault surface end? Recommended: at the edge
  of the fault frame support, as in Python, because parity with Python is the
  proof of this spec, and a clip to the fault ellipsoid changes the shape that
  users know. A clip to the ellipsoid can be an option of a later spec.]
- **FR-006** (story 1): A surface of a feature that has a cut, or of a fault
  with a cut, MUST end at the cut.
  [NEEDS CLARIFICATION: How does a surface end at a cut or a fault? Recommended:
  as Python (the cells with no value are left out, and a surface of a faulted
  feature crosses the fault cells), because parity is the proof of this spec. An
  exact cut of the triangles along the cut surface and along the faults is a
  later spec.]
- **FR-007** (story 3): With no value, or with a count of values, the engine
  MUST choose the values as Python does (Context).
- **FR-008** (story 4): The engine MUST make a block model on the cell centres
  of the model box, with one cell less than the node count on each axis, as in
  Python. The caller MUST be able to give the cell counts. The block model MUST
  have the origin, the cell size, the cell counts, the unit id of each cell in
  x-fastest order, and the table of unit ids with the unit name, the group and
  the colour.
- **FR-009** (story 4): The caller MUST be able to add to the block model the
  value of named features at each cell, and the fault displacement.
- **FR-010** (story 5): The engine MUST write the surfaces and the block model
  to files.
  [NEEDS CLARIFICATION: Which file formats does the engine write? Recommended:
  the results in memory as plain arrays, and the legacy VTK format (surfaces as
  polygon data, block model as a structured grid), because it has no external
  library, and ParaView, pyvista and the viewer read it. OMF, GOCAD, geoh5 and
  the other Python formats stay in Python over the arrays of spec 028.]
- **FR-011** (story 1): A request for surfaces or for a block model MUST NOT
  solve, and MUST NOT change the model.
- **FR-012** (story 1): A request for one feature that is blocked or not built
  MUST give an error that names it. A request for all the surfaces MUST give the
  surfaces of the features that the engine built, and name each feature that it
  left out and the reason.
  [NEEDS CLARIFICATION: Is this spec built now, for the features that the
  engine builds after specs 019 and 020, or after the feature specs 021 to 026?
  Recommended: now, with the partial result of FR-012, because spec 028 and
  `loop_link` need surfaces, and each later feature spec then adds surfaces with
  no change to this spec.]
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
  [NEEDS CLARIFICATION: What is "agree" for the same field values? Recommended:
  the same set of vertices and the same area, and not the same triangles,
  because marching cubes methods split the ambiguous cells in different ways
  and each split is correct.]

## Success criteria

- **SC-001**: With the same feature values on the same surface grid (fields
  that Python solved, loaded into the engine), for each surface of the golden
  cases of SC-002: the Hausdorff distance to the Python surface is at most 1e-6
  times the largest box side, the area differs by at most 1e-6 of the Python
  area, and the vertex count differs by at most 1 %.
- **SC-002**: For `an_flat_layers`, `an_dipping_plane`,
  `an_erosional_unconformity`, `ex_basic_4_multiple_groups`,
  `ex_basic_5_using_stratigraphic_column`, `an_fault_throw`, `an_fault_tip`,
  `ex_basic_6_unconformities_and_faults`, `ex_basic_7_fault_parameters_a` to
  `d` and `ex_advanced_1_map_with_faults`, built from the recipe by the engine:
  each stratigraphic and fault surface has a Hausdorff distance to the Python
  surface of at most 1e-3 times the largest box side (spec 008), and an area
  that differs by at most 1 % of the Python area.
- **SC-003**: For `an_flat_layers`, each vertex of each stratigraphic surface is
  at most 1e-3 times the largest box side from the known depth. For
  `an_fault_throw`, each vertex of the fault surface is at most 1e-3 times the
  largest box side from the known fault plane.
- **SC-004**: For the cases of SC-002, the block model on 100 x 100 x 50 cells
  has the unit id of Python for 100 % of the cells farther than 1e-3 times the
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
- **SC-009**: For each exported format, a write and a read of 3 cases of SC-002
  give the same vertices, triangles, cells and properties, with each coordinate
  within 1e-9 times the largest box side.
- **SC-010**: A request for surfaces or for a block model gives 0 solves.
- **SC-011**: Each edge case has at least 1 test with a stated expected result.
- **SC-012**: `an_erosional_unconformity` goes from the recipe to exported
  surfaces and a block model with no Python.

## Risks

- The engine solves fields that differ a little from those of Python (specs
  010 and 011). SC-002 measures the sum of the two differences: the solve and
  the surface.
- The Python surfaces of faulted features cross the faults. A Hausdorff
  distance near a fault can be more than the tolerance if the two engines
  put the fault in a different cell. Such a failure needs a decision of the maintainer.
- Some golden cases give no gradient at some points of the fault edge (spec
  008). A surface vertex there can have no normal.
- The direction convention of the normals and the order of the stratigraphic
  surfaces come from a read of the Python code. No run has confirmed them.
- The time limits of SC-006 and SC-007 depend on the test machine. The plan
  MUST name it.

## Out of scope

- Surfaces of folds, of faulted faults, of abutting faults, of splays and of
  domain faults. Each feature spec (specs 021 to 026) makes its features
  evaluate, and this spec then gives their surfaces.
- An exact cut of the surfaces along unconformities and faults (FR-006).
- `regions` entries (spec 026).
- Surfaces on a mesh that is not a regular grid, and adaptive grids.
- A cache of surfaces in the model.
- The Python object, the command line and the `loop_link` adapter (spec 028).
- Surfaces in the WASM package.
- A change of the recipe format or of the Python `GeologicalModel`.
- The export of the data points of a model.

## Dependencies

- Spec 019 (faults): the fault surfaces and the surfaces of faulted features.
- Spec 020 (geological history): the units, the groups, the boundary values,
  the colours and the unit ids.
- Specs 017 and 018 through these specs.
- Spec 028 depends on this spec.

## Clarifications

None yet. Five open questions are inline in the requirements (the
NEEDS CLARIFICATION items of FR-005, FR-006, FR-010, FR-012 and FR-017).
