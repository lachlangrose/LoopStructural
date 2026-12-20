# Feature spec: Intrusions in the Rust engine

**Feature**: `032-native-intrusions` | **Created**: 2026-12-20 | **Status**: Draft

**Input**: An intrusion feature in the Rust engine: a frame from a host
feature gives the shape directions, a conceptual shape (tabular or
ellipsoid) gives a closed prior, and a residual interpolation fits the
contact data. The intrusion cuts older features. The spec 031 recipe builder
can add it.

<!--
A spec says WHAT the user needs and WHY. It does not say HOW.
Write in ASD-STE100 Simplified Technical English.
-->

## Context

- `GeologicalModel.create_and_add_intrusion` builds an intrusion in Python
  only. It builds a structural frame from synthetic constraints, fits
  thresholds with RBF interpolators, and uses conceptual shape functions with
  an undocumented calling form. `INTRUSIONS.md` lists its defects:
  `intrusion_steps` does not work against the present stratigraphic column,
  the feature has no gradient, and the builder holds about 20 attributes.
- The Rust engine (specs 016 to 028) builds foliations, unconformities,
  faults, folds, domain faults and regions from a version 3 recipe. Spec 020 already
  has the intrusion as a structural event of the history (FR-001, FR-018),
  but only as a placeholder: the update reports it as not built (spec 020
  story 2, scenario 7). A domain fault list can name an intrusion (the domain fault list rule
  of spec 026). ROADMAP Stage 6 and spec 013 leave native intrusions to
  their own spec.
- The finite difference interpolator (FDI) of the engine already has a
  directional regularisation (used by folds).
- Spec 031 (draft) gives a Python recipe builder with `GeologicalModel`
  method names. It has no intrusion method.

## Decisions before this spec

- Spec 028: the Python object `loop_model_core.Model` and the recipe mapping
  input. `GeologicalModel` does not change in 1.x.
- Spec 031: the recipe builder uses the names and main arguments of
  `GeologicalModel`, and an argument that the engine does not support gives
  an error that names it.
- Design discussion of 2026-12-20 (maintainer): the intrusion field is a
  conceptual shape in the coordinates of a frame plus a residual that the
  interpolator fits to the data. The frame comes from a host feature. The
  regularisation of the residual makes the surface close. The parameter fit
  of the shape, the Laplacian term, boundary values on the box, more shapes,
  scaling-law priors, `intrusion_steps`, `marginal_faults` and roof or floor
  labels are not in this spec.

## Place in the code

- The model engine owns the intrusion: the recipe entry, the frame from a
  host feature, the conceptual shapes, the prior, the build, and the cut of
  older features. Geology stays in the model crate (spec 013 FR-017). The
  common crate does not change.
- The finite difference interpolator gets one new method setting: a
  screening weight that pulls the residual to zero away from the data. Its
  default is 0, so the features that build today do not change. The
  directional regularisation is used as it is.
- The recipe stays version 3. The intrusion is a new feature kind and a new
  history event. Old recipes load with no change.
- The surfaces and the block model (spec 027) show the intrusion and its
  cut.
- The spec 031 builder gets the intrusion method. The gallery gets a v2
  intrusion example.
- Only FDI builds an intrusion. PLI and P2 give the unsupported error of
  spec 013 FR-015.

## User and ownership

- **User**: a geologist or modeller who has contact points of a sill, a dyke
  or a pluton, from a map or drill holes. Today the user calls the Python
  `create_and_add_intrusion` and must give a frame data set, roof or floor
  labels, side labels and contact anisotropies. The result has no gradient.
- **Smallest useful result**: the user adds one tabular intrusion with its
  contact points and a host foliation to a recipe (or with the spec 031
  builder), builds it on the engine, and gets a closed intrusion surface that
  passes through the contact points and cuts the older features.
- **Must not change**: the public `GeologicalModel` API and its Python
  intrusion path (constitution), the features that the engine builds today,
  and the spec 028 Python object.

## User scenarios and tests

### User story 1: A tabular intrusion from contact points (priority: P1)

The user has a foliation and the contact points of a sill. The user adds an
intrusion to the recipe: its contact points, the host foliation, a
direction for the frame, the tabular shape and its parameters (centre,
length, width, thickness). The engine builds the intrusion after the host.
The intrusion surface is closed, passes through the contact points and cuts
the foliation.

**Why this priority**: a sill in a layered host is the most common case and
the case of the only intrusion data set of the package. It proves the frame,
the shape, the residual and the cut together.

Main scenario:

1. The user gives the recipe with the intrusion entry to the engine.
2. The engine loader checks the entry: the host is an older feature, the
   shape and its parameters are known, the method is FDI.
3. The engine builds the host. It makes the frame of the intrusion from the
   host field and the direction.
4. The engine evaluates the shape in the frame coordinates at the data and
   subtracts it from the data (the prior).
5. The engine gives the residual constraints to FDI, with the directional
   regularisation along the frame and the screening weight.
6. FDI solves the residual. The intrusion value is the prior plus the
   residual. Its gradient is the sum of the two gradients.
7. The engine applies the intrusion cut to the older features. The surfaces
   and the block model show the intrusion.

**Independent test**: a synthetic model with a flat foliation and contact
points sampled from an analytic tabular sill. The test builds it on the
engine and checks the contact misfit, the closure and the cut.

**Acceptance scenarios**:

1. **Given** a recipe with a foliation and a tabular intrusion with contact
   points, **When** the engine builds it, **Then** the 0 isosurface of the
   intrusion passes through the contact points within SC-001 and is closed
   inside the box (SC-002).
2. **Given** a built intrusion, **When** the user evaluates the foliation at
   a point inside the intrusion, **Then** the foliation has no value there
   and the unit id is the intrusion unit.
3. **Given** a built intrusion, **When** the user asks for its gradient,
   **Then** the engine returns a finite gradient at each point in the box.
4. **Given** points known to be inside and outside, **When** the engine
   builds the intrusion, **Then** each inside point has a value below 0 and
   each outside point a value above 0.
5. **Given** a recipe with an intrusion that names PLI or P2, **When** the
   engine loads it, **Then** it gives the unsupported error that names the
   intrusion and the method.
6. **Given** a recipe with no intrusion, **When** the engine builds it,
   **Then** the values are equal to the values of the engine before this
   spec (SC-003).
7. **Given** a built model with an intrusion, **When** the user edits the
   intrusion data or a shape parameter and updates, **Then** the update
   solves only the intrusion and the features that depend on it, and the
   host is not solved again.
8. **Given** a built model with an intrusion, **When** the user makes the
   surfaces and the block model, **Then** the intrusion surface is in the
   surfaces, and each cell centre with an intrusion value below 0 has the
   intrusion unit id.
9. **Given** a built intrusion, **When** the user reads the build report,
   **Then** the report gives the largest contact misfit of the intrusion,
   and it is equal to the largest |f| at the contact points.
10. **Given** a history with an intrusion event, **When** the engine builds
    it, **Then** the update reports the intrusion as built, not as a
    placeholder.
11. **Given** an older fault and a younger intrusion that crosses it,
    **When** the engine builds them, **Then** the fault has no value and no
    displacement at points inside the intrusion.
12. **Given** a tabular intrusion with a thickness of 50 m in world units,
    and contact points sampled from that shape, **When** the engine builds
    it, **Then** the thickness of the intrusion along coordinate 0 at the
    centre is 50 m within 0.1 of the FDI cell size.

### User story 2: A pluton, a dyke and a faulted intrusion (priority: P2)

The user adds an ellipsoid intrusion (a pluton), a tabular intrusion whose
host is a fault (a dyke), and an intrusion that a younger fault displaces.

**Why this priority**: these use the same frame, shape and residual as
story 1 with another shape or host. They are common, but story 1 is useful
without them.

**Independent test**: one synthetic case for each: the ellipsoid case
checks SC-001 and SC-002; the dyke case checks that the thin direction of
the intrusion follows the fault normal; the faulted case checks that the
contact points on both sides of the fault are within SC-001.

**Acceptance scenarios**:

1. **Given** an ellipsoid intrusion with contact points, **When** the engine
   builds it, **Then** SC-001 and SC-002 pass.
2. **Given** a tabular intrusion whose host is a fault, **When** the engine
   builds it, **Then** the thin direction of the intrusion follows the fault
   normal.
3. **Given** an intrusion and a younger fault that displaces it, **When**
   the engine builds them, **Then** the contact points on both sides of the
   fault are within SC-001.

### User story 3: Add an intrusion with the recipe builder (priority: P2)

The user calls `add_intrusion` on the spec 031 builder with the
contact rows, the host, the direction, the shape and its parameters, and
builds the model. A v2 gallery example shows a sill in a layered model.

**Why this priority**: the recipe mapping of story 1 already gives the
feature. The builder method makes it easier to use, but it is not needed to
use it.

**Independent test**: a test makes the story 1 model with the builder and
compares the values with the values from the recipe mapping (difference 0).
The v2 example runs with no error.

**Acceptance scenarios**:

1. **Given** a builder with a foliation and `add_intrusion`,
   **When** the user builds it, **Then** the model is equal to the model
   from the same recipe mapping (SC-005).
2. **Given** a builder, **When** the user calls `add_intrusion`
   with an old Python argument, **Then** the call fails and names the
   argument.
3. **Given** the v2 intrusion example, **When** the test suite runs it,
   **Then** it runs with no error and makes the intrusion surface.

### Edge cases

- The host feature is younger than the intrusion or does not exist: the
  loader error names the intrusion and the host.
- The direction is parallel to the host gradient at a node: the frame uses
  the frame of the nearest node where the direction is not parallel, and
  the build report gives the count of such nodes. If the direction is
  parallel at all nodes, the build error names the intrusion.
- The host gradient is zero or not finite at a node: the frame uses the
  direction of the nearest node with a finite gradient, and the build report
  gives the count of such nodes. The build does not stop.
- A row of kind `contact` or `outside` on a unit that is not an intrusion
  unit: the load error names the row and the unit.
- A large data set (1,000,000 contact rows): the engine builds the
  intrusion with all rows and with no change of values.
- A shape parameter is zero or negative, or a shape name is unknown: the
  loader error names the intrusion and the parameter.
- The intrusion has no contact points: the loader error names it.
- Contact points far outside the shape: the residual moves the surface to
  them; the build report gives the largest misfit.
- The old Python intrusion columns (`intrusion_contact_type`,
  `intrusion_side`, `intrusion_anisotropy`) are in the data: the engine
  ignores them, with a warning that names the columns.
- A spec 031 builder call with an old Python argument
  (`intrusion_frame_parameters`, `intrusion_lateral_extent_model`, ...): the
  call fails and names the argument (spec 031 FR-007).

## Requirements

### Functional requirements

- **FR-001** (story 1): The engine MUST build the intrusion event of the
  spec 020 history, which today is a placeholder. The version 3 recipe MUST
  accept the intrusion feature settings. Recipes with no intrusion MUST
  load with no change.
- **FR-002** (story 1): The frame coordinate 0 direction MUST be the host
  gradient. Coordinate 1 MUST be the user direction made orthogonal to
  coordinate 0. Coordinate 2 MUST be orthogonal to both.
- **FR-003** (stories 1 and 2): The host MUST be any older built feature
  with a gradient: a foliation or a fault.
- **FR-004** (stories 1 and 2): The engine MUST give two conceptual shapes:
  tabular (an elliptical plan with a constant thickness) and ellipsoid. Each
  shape MUST take its parameters from the recipe and MUST give a value below
  0 inside and above 0 outside, in frame coordinates.
  The shape centre MUST be in world coordinates, and the lengths, widths,
  thicknesses and radii MUST be world distances. The engine MUST scale the
  frame coordinates to distance with the norm of the host gradient.
- **FR-005** (story 1): The intrusion data MUST be contact points (value 0),
  and optional inside points, outside points and contact normals.
  The intrusion event MUST declare one unit. The recipe gives its name and
  colour; the default name is the intrusion name. The rows are observations
  of that unit (spec 020): contact points have the new kind `contact`,
  inside points the kind `inside`, outside points the new kind `outside`,
  and contact normals the kind `orientation`. The kinds `contact` and
  `outside` MUST be valid only for an intrusion unit; on another unit they
  give a load error that names the row and the unit.
- **FR-006** (story 1): The engine MUST fit a residual to the data minus the
  shape value. The intrusion value MUST be the shape value plus the
  residual, and its gradient the sum of the two gradients.
- **FR-007** (story 1): The residual MUST use the FDI regularisation, the
  directional regularisation along the frame directions, and a screening
  weight.
- **FR-008** (story 1): FDI MUST accept a screening weight; the default
  of the other features does not change.
  (Plan OP1: the screening weight is the existing FDI `ridge_factor`; the
  other features keep 1e-8.)
- **FR-009** (story 1): An intrusion that names PLI or P2 MUST give the
  unsupported error of spec 013 FR-015.
- **FR-010** (story 1): An intrusion MUST cut the older features as an
  erode unconformity does (spec 018), and MUST have its own unit in the
  block model.
  An intrusion MUST also cut the older faults by its place in the history:
  an older fault has no value and no displacement inside the intrusion. An
  explicit list wins, as for an erode unconformity (spec 020).
- **FR-011** (story 2): A younger fault MUST displace an intrusion as it
  displaces a foliation (specs 019 and 022).
- **FR-012** (story 1): An edit of the intrusion data, shape or parameters
  MUST solve only the intrusion and the features that depend on it.
- **FR-013** (story 1): The surfaces and the block model of spec 027 MUST
  include the intrusion surface and its cut.
- **FR-014** (story 1): The build report MUST give the largest contact
  misfit of each intrusion.
- **FR-015** (story 3): The spec 031 builder MUST give
  `add_intrusion` (spec 031 FR-002 name of the v1
  `create_and_add_intrusion`) with the host, the direction, the shape, the
  shape parameters and the data rows. It MUST reject the old Python
  intrusion arguments with an error that names them.
- **FR-016** (story 3): The v2 gallery MUST have an intrusion example.
- **FR-017**: The Python `GeologicalModel.create_and_add_intrusion` MUST NOT
  change. Its existing tests MUST pass with no change.
- **FR-018** (story 1): An intrusion MUST name a host feature that is older
  in the history, and a direction.
- **FR-019** (story 1): The engine MUST set a default screening weight and
  default anisotropy weights along the frame for an intrusion. The plan
  chooses the defaults from the synthetic cases and records them.
- **FR-020** (story 1): The recipe MUST be able to set each weight
  of FR-019.
- **FR-021** (story 1): A domain fault list that names an intrusion MUST
  put the intrusion on that side, as for the other older events (the domain fault list rule
  of spec 026).

## Success criteria

- **SC-001**: In the synthetic tabular and ellipsoid cases, the mean of
  |f| at the contact points is at most 0.1 of the FDI cell size.
- **SC-002**: In the synthetic cases, the 0 isosurface of the intrusion has
  0 open edges inside the box (it is closed).
- **SC-003**: All golden cases and engine tests with no intrusion give
  values equal to the values before this spec (difference 0).
- **SC-004**: In the synthetic cases, the gradient is finite at 100 % of the
  evaluation points.
- **SC-005**: The builder model of story 3 and the recipe mapping model
  give equal values (difference 0).
- **SC-006**: Build time: no limit in this spec.

## Risks

- The screening term alone may not close the surface well when the data is
  sparse or far from the shape. Way back: the intrusion is additive and has
  no effect on models that do not use it. If SC-002 fails on real data, a
  later spec adds a Laplacian term and box boundary values.
- The default weights come from synthetic cases and may not suit real data.
  The recipe can set each weight.
- The FDI screening setting touches the shared interpolator. Its default 0
  and SC-003 keep the other features unchanged.

## Out of scope

- A fit of the shape parameters to the data. The user gives them.
- Shapes other than tabular and ellipsoid (laccolith, lopolith, cone sheet,
  ring dyke).
- Scaling-law priors for the shape size.
- `intrusion_steps`, `marginal_faults`, sill splitting and roof or floor
  labels.
- A frame from plain vectors with no host feature.
- PLI and P2 intrusions.
- A Laplacian term and boundary values on the box.
- Any change to the Python `GeologicalModel` intrusion path.

## Dependencies

- Spec 020: the version 3 recipe and the history. Spec 032 changes it: the
  intrusion event is built, so scenario 7 of story 2 of spec 020 no longer
  holds for an intrusion, and the observation kinds get `contact` and
  `outside` for intrusion units (FR-005).
- Spec 026: a domain fault list can name an intrusion (FR-021).
- ROADMAP.md Stage 6: spec 032 replaces the Phase D plan of `INTRUSIONS.md`
  for the engine. ROADMAP.md gets this decision when the spec is accepted
  (constitution).
- Spec 018: the cut of an unconformity (the intrusion cut is of the same
  kind).
- Spec 019 and 022: faults that displace a younger or older feature.
- Spec 025: the FDI directional regularisation in the recipe path.
- Spec 027: surfaces and the block model.
- Spec 028: the Python object.
- Spec 031: the recipe builder. Spec 032 adds a method to it.

## Clarifications

### Session 2026-12-20

- Q: Name? A: `032-native-intrusions`.
- Q: How does 032 connect to spec 031? A: spec 032 depends on spec 031 and
  adds the intrusion method to the builder and a v2 gallery example. Spec 031
  gets only a note that spec 032 adds intrusions.
- Q: What happens to the Python `create_and_add_intrusion`? A: no change in
  1.x. The 2.0 delegation decision of spec 028 handles it.
- Q: What data does the user give? A: contact points (required), points
  known to be inside or outside (optional), and contact normals (optional).
  No roof or floor labels.
- Q: Where do the conceptual shapes live? A: in the model engine crate.
- Q: Does the recipe version change? A: no. The intrusion entry is additive
  in version 3.
- Q: How does the interpolator get the screening term? A: an FDI method
  setting with default 0.
- Q: Which methods build an intrusion? A: FDI only. PLI and P2 give the
  unsupported error.
- Q: Which feature can be the host? A: any older built feature with a
  gradient: a foliation (sill) or a fault (dyke).
- Q: What does the intrusion do to older features? A: it cuts them as an
  erode unconformity does, and it has its own unit.
- Q: Can a younger fault displace an intrusion? A: yes, as for foliations.
- Q: Success numbers? A: contact misfit at most 0.1 cell, 0 open edges,
  0 change to cases with no intrusion, no build time limit.
- Q: The host gradient is zero or not finite at a node? A: use the nearest
  node with a finite gradient, and report the count.
- Q: Who sets the default weights? A: the plan, from the synthetic cases;
  the recipe can set each one.
- Q: Way back if the screening term does not close the surface? A: accept
  the risk; a later spec adds the Laplacian term and box values.

### Session 2026-12-20 (gap mode, after review)

- Q: Units of the shape parameters? A: world distance; the centre is in
  world coordinates. The engine scales the frame to distance with the norm
  of the host gradient.
- Q: How do intrusion rows map to the spec 020 observation kinds? A: the
  intrusion event declares one unit (name and colour from the recipe,
  default name = intrusion name). Contacts are the new kind `contact`,
  inside points `inside`, outside points the new kind `outside`, normals
  `orientation`. `contact` and `outside` are valid only for an intrusion
  unit.
- Q: Does an intrusion cut older faults? A: yes, as an erode unconformity:
  by its place in the history, and an explicit list wins.
