# Feature spec: One vector column set with a vector type

**Feature**: `033-vector-type-column` | **Created**: 2026-12-20 | **Status**: Draft

**Input**: Instead of recording `nx ny nz`, `gx gy gz` and `tx ty tz`, record
the vector components once as `vx vy vz` and add a column that gives the type
of measurement. The type is normal when nothing is given. The recipe builder
also gets setter methods for each type, because storing all three column sets
is clunky.

<!--
Language: ASD-STE100 Simplified Technical English where possible.
WHAT and WHY only. Types, files and functions go in plan.md.
-->

## Context

A version 3 data table today has three sets of vector columns: `nx ny nz`
(normal), `gx gy gz` (gradient) and `tx ty tz` (tangent). A row uses at most
one set, so in most rows six of the nine cells are empty. A user who makes a
table by hand must know three column names for the same idea. The recipe
builder of spec 031 must pass all nine columns through.

The version 3 format is not released yet. It is only on the
`loopstructural2` branch. So the format can change now with no new version
number.

## Decisions before this spec

- A new spec owns the change. Specs 016, 017, 019, 020, 028 and 031 stay as
  the records of what they built (2026-12-20).
- The new columns are `vx vy vz` and `vector_type` (2026-12-20). The name
  `kind` is not used, because the `kind` column already says if a unit row is
  `top`, `base`, `inside` or `value`.
- Only the conversion tools read the old columns: the version 2 to
  version 3 converter and the explicit import of story 5 (2026-12-20; the
  import part from plan OP4). The engine load, the builder tables and the
  edits reject them.
- The recipe builder accepts the new columns in a table, and also gets one
  setter method for each vector type (2026-12-20).

## Place in the code

- The engine data table: reads `vx vy vz` and `vector_type`, and rejects the
  old columns.
- The version 2 to version 3 converter: turns the old columns into the new
  ones.
- The unit data tables of a version 3 recipe: use the new columns.
- The Python Model object (spec 028) and the command line: give and save
  tables with the new columns.
- The recipe builder (spec 031): passes the new columns through, and gets the
  setter methods.
- The golden version 3 files, the v2 examples and the tests that write
  version 3 tables: use the new columns.

The project has no architecture model, so this spec has no `arch-impact`
block.

## User and ownership

- **Users**: a geologist who makes a data table by hand or in a notebook, and
  a developer who writes version 3 tables from code.
- **Owner of the data**: the engine data table owns the meaning of each
  column. The converter and the builder only make tables for it.
- **Must not change**:
  - `GeologicalModel` and its data columns (version 1). The Python API is a
    hard boundary.
  - The version 2 recipe format.
  - The meaning of a normal, a gradient and a tangent in the solve. A model
    built from the new columns must give the same values as the same model
    built from the old columns.

## User scenarios and tests

### User story 1: One set of vector columns in a version 3 table (P1)

A user gives orientation data in a version 3 table as `vx vy vz`, with a
`vector_type` column for the rows that are not normals. The engine builds the
same model as from the old columns.

**Why this priority**: it is the change the user asked for. All the other
stories depend on it.

**Independent test**: build each golden case from a version 3 table with the
new columns and from the same data with the old columns (through the
converter), and compare the values.

**Acceptance scenarios**:

1. Given a version 3 table with `vx vy vz` and no `vector_type` column, when
   the model is built, then each vector row is a normal.
2. Given a row with `vector_type` `gradient`, when the model is built, then
   the row is a gradient constraint, as a row with `gx gy gz` was before.
3. Given a row with `vector_type` `tangent`, when the model is built, then
   the row is a tangent constraint, as a row with `tx ty tz` was before.
4. Given a row with an empty `vector_type` cell and a vector, when the model
   is built, then the row is a normal.
5. Given `vector_type` values `Gradient` and `GRADIENT`, when the model is
   built, then both rows are gradients.
6. Given a version 3 table with a `strike`, `dip` or `polarity` column, when
   the table loads, then the load fails with an error that names the columns
   and points to the strike and dip import (story 5). The model stores one
   reference to each orientation, the vector, so two forms cannot disagree.
   (The old rule, a gradient made from the strike and the dip, moves to the
   import of story 5.)
7. Given each golden case, when it is built from the new columns and from the
   old columns through the converter, then the solved values are the same
   (SC-001).

### User story 2: Clear errors for bad vector rows (P1)

A user who makes a mistake in a vector row gets an error that names the row
and the problem, before any solve.

**Why this priority**: one `vector_type` cell now changes what a row means,
so a silent mistake changes the model.

**Independent test**: load tables with each mistake and check the error.

**Acceptance scenarios**:

1. Given a `vector_type` value that is not `normal`, `gradient` or `tangent`,
   when the table loads, then the load fails with an error that names the
   row, the value and the three valid values.
2. Given a row with one or two of `vx vy vz` and not all three, when the
   table loads, then the load fails with an error that names the row and the
   empty components.
3. Given a row with a `vector_type` and no vector, when
   the table loads, then the load fails with an error that names the row.
4. Given a version 3 table with any of `nx ny nz gx gy gz tx ty tz`, when the
   table loads, then the load fails with an error that names the old columns
   and says to use `vx vy vz` and `vector_type` or the converter.

### User story 3: The converter writes the new columns (P1)

A user converts a version 2 recipe and gets a version 3 table with the new
columns only.

**Why this priority**: the converter is the only path for old data now.

**Independent test**: convert each golden case and check the columns and the
rows.

**Acceptance scenarios**:

1. Given a version 2 table with `nx ny nz` rows, when it is converted, then
   each row has the same values in `vx vy vz` and `vector_type` `normal`.
2. Given `gx gy gz` rows and `tx ty tz` rows, when they are converted, then
   the rows have `vector_type` `gradient` and `tangent`.
3. Given a version 2 row with two vector sets (for example a normal and a
   gradient), when it is converted, then the converter writes one row for
   each vector set, with the same position, feature and other cells, and a
   note that gives the number of rows it split.
4. Given a converted table, when it is read, then it has none of the old
   columns and no `strike`, `dip` or `polarity` column.
5. Given a version 2 table with `strike`, `dip` and `polarity` rows, when it
   is converted, then each row has the vector of the import (story 5), with
   the polarity applied, as `vx vy vz` with `vector_type` `gradient`.
   A version 2 row with both a strike and a dip and a vector fails the
   conversion with the error of the import (plan OP2).

### User story 4: Builder setter methods for each vector type (P2)

A notebook user adds normals, gradients or tangents to a feature with one
method call for each type, or passes a table with the new columns.

**Why this priority**: the table path of story 1 already works in the
builder. The setters make the notebook code shorter and clearer.

**Independent test**: build the same feature with the setters and with a
table, and compare the recipes.

**Acceptance scenarios**:

1. Given a builder, when the user calls the normals setter with positions and
   vectors for a feature, then the recipe table has those rows with
   `vector_type` `normal`.
2. Given the gradients setter and the tangents setter, when they are called,
   then the rows have `vector_type` `gradient` and `tangent`.
3. Given the same data given once with the setters and once as a table with
   `vx vy vz` and `vector_type`, when the recipes are made, then they are the
   same.
4. Given a setter call with vectors that do not have 3 components, or a
   different number of positions and vectors, when it is called, then it
   fails with an error that names the call and the problem.
5. Given a builder table with any of the old columns, when the builder adds
   it, then it fails with the same error as the engine load (story 2,
   scenario 5).

### User story 5: Strike and dip as an import and an export (P2)

A user with strike and dip measurements imports them into a table, and can
export a table with strike and dip for other software. The model never
stores strike and dip.

**Why this priority**: geologists record strike and dip. Without an import
they must compute vectors by hand.

**Independent test**: import a table with strike, dip and polarity, export
it again, and compare the angles and the stored vectors.

**Acceptance scenarios**:

1. Given a table with `strike`, `dip` and no vector, when the user imports it
   (in the Python Model object, the recipe builder or the command line), then
   each row gets the unit vector that a strike and a dip gave before, as
   `vx vy vz` with `vector_type` `gradient`, and the result has no `strike`,
   `dip` or `polarity` column.
2. Given a `polarity` of -1 (or 0) on a row, when it is imported, then the
   stored vector points the other way. This holds for a row with a strike and
   a dip and for a row with a vector (`vx vy vz`, or `nx ny nz` in the
   converter), as `ProcessInputData` of version 1 does for vectors.
3. Given an import with a chosen vector type (for example `normal`), when it
   runs, then each converted row gets that type.
4. Given a row with a vector and also a strike and a dip, when it is
   imported, then the import fails with an error that names the row.
5. Given a model, when the user exports a table with strike and dip, then
   each `normal` and `gradient` row gets the strike and the dip of its
   vector, and each `tangent` row has empty strike and dip cells, with a note
   that gives their number. The export gives angles only: the length of a
   `normal` vector, which the normal constraint uses, is not in the export.
6. Given a table, when it is imported and then exported, then each strike and
   dip differs from the input by no more than 1e-9 degrees (SC-006).

### Edge cases

- **Old columns in a version 3 table**: a load error (story 2, scenario 5).
  The converter is the only reader of the old columns.
- **A row with two vector sets in version 2**: the converter splits it into
  one row for each set (story 3, scenario 3).
- **A zero vector**: handled as the old columns handled it. This spec does
  not change the solve.
- **Polarity**: today `polarity` only flips the vector made from a strike
  and a dip. The import applies it to the vector, so the stored table has no
  `polarity` column. A stored vector already points the right way.
- **A strike and dip row that also has a vector**: the import fails with an
  error that names the row, because the row has two orientations.
- **Weights**: the `w` column applies to the row as before. A version 2 row
  that the converter splits gives its weight to each new row.
- **Unit data tables**: the unit data tables of a version 3 recipe use
  `vx vy vz` and `vector_type` too.
- **Large tables**: a table of 1 000 000 rows loads in no more than 1.10
  times the time of the old columns.
- **Tables from `Model` and the command line**: every table that the engine
  gives or saves uses the new columns only.

## Requirements

- **FR-001**: The engine must read the vector of a version 3 row from the
  columns `vx vy vz`.
- **FR-002**: The engine must read the type of the vector from the column
  `vector_type`, with the values `normal`, `gradient` and `tangent`, in any
  letter case.
- **FR-003**: The engine must use the type `normal` for a vector row with no
  `vector_type` column or an empty `vector_type` cell.
- **FR-004**: The engine must give a row of each type the same constraint
  that a row in the old columns of that type gave.
- **FR-005**: The engine must store each orientation only as `vx vy vz` and
  `vector_type`. A version 3 table with a `strike`, `dip` or `polarity`
  column must fail the load with an error that names the columns and points
  to the import.
- **FR-006**: The engine must fail the load, with an error that names the
  row, for: an unknown `vector_type` value; a row with one or two of the
  three components; and a row with a `vector_type` and no vector.
- **FR-007**: The engine must fail the load of a version 3 table that has any
  of the columns `nx ny nz gx gy gz tx ty tz`. The error must name the
  columns and point to the new columns and to the converter.
- **FR-008**: The version 2 to version 3 converter must write each old vector
  set as `vx vy vz` with the matching `vector_type`, and write none of the
  old columns.
- **FR-009**: The converter must turn version 2 `strike`, `dip` and
  `polarity` columns into vectors with the rule of the import (FR-017), and
  write no `strike`, `dip` or `polarity` column.
- **FR-010**: The converter must split a version 2 row with two or more
  vector sets into one row for each set, copy the other cells to each row,
  and give a note with the number of rows it split.
- **FR-011**: The unit data tables of a version 3 recipe must use `vx vy vz`
  and `vector_type`.
- **FR-012**: Every table that the engine, the Python Model object or the
  command line gives to a user or saves must use the new columns only.
  Internal structures that only the engine and its tests read (the prepared
  data, the constraint list) can keep their own names. This includes
  the output column list of the engine's observations and the numeric
  columns of the saved table, which today include `strike`, `dip` and
  `polarity`.
- **FR-013**: The recipe builder must accept tables with `vx vy vz` and
  `vector_type`, and reject tables with the old columns with the same error
  as the engine load.
- **FR-014**: The recipe builder must have one setter method for each vector
  type (normals, gradients, tangents). Each takes a feature, positions,
  vectors and optional weights, and adds rows with the matching
  `vector_type`.
- **FR-015**: The golden version 3 files, the v2 examples and the tests that
  write version 3 tables must use the new columns.
- **FR-016**: `GeologicalModel` and the version 2 format must not change.
- **FR-017**: The Python Model object, the recipe builder and an option of
  the command line's convert command must offer an import that turns
  `strike` and `dip` columns into `vx vy vz` and `vector_type`, with the
  vector of the rule that the engine used before. The import uses `gradient`
  unless the user picks another type. The import also reads the old columns
  `nx ny nz`, `gx gy gz` and `tx ty tz`, so a version 1 table needs one call.
- **FR-018**: The import must apply the `polarity` column to every
  orientation it imports, the vectors from a strike and a dip and the given
  vectors, and must store no `polarity` column.
- **FR-019**: The import must fail, with an error that names the row, for a
  row with both a vector and a strike and a dip.
- **FR-020**: The Python Model object and the command line must offer an
  export that adds `strike` and `dip` columns from the vectors of the
  `normal` and `gradient` rows.
- **FR-021**: The decision that version 3 tables store each orientation only
  as `vx vy vz` and `vector_type` must be recorded in `ROADMAP.md`.

## Success criteria

- **SC-001**: For every golden case with no split row, the values solved
  from a version 3 table with the new columns equal, with a difference of 0,
  the values solved from the same data in the old columns before this spec.
  For a case with a split row, they agree within the golden tolerance of
  spec 008.
- **SC-002**: Each error case of story 2 and story 4, scenario 4, gives an
  error that names the row or the call; 100 % of the cases are covered by a
  test.
- **SC-003**: Loading a table of 1 000 000 vector rows takes no more than
  1.10 times the time it took with the old columns, on the same machine.
- **SC-004**: A search of the version 3 files, the v2 examples and the
  engine's output tables finds 0 uses of the old column names, apart from the
  converter and its tests.
- **SC-005**: For each golden case, the recipe made with the builder setters
  equals the recipe made from a table with the new columns: 0 differences.
- **SC-006**: An import and then an export of strike and dip gives each
  angle back within 1e-9 degrees, for 10 000 random orientations.

## Risks

- **A hidden reader of the old columns**: code that reads `gx` or `nx` by
  name (for example the fault geometry and the fold fit) silently gets no
  data. Way back: the plan lists every reader; SC-001 fails if one is missed.
- **Other readers of `polarity`**: the fault code and the saved table also
  read `polarity` today. If any of them uses it for rows that are not strike
  and dip rows, removing the column changes the model. Way back: the plan
  checks each reader; SC-001 fails if one changes a value.
- **Row order after a split**: a split changes the row count and can change
  the order of rows. SC-001 then compares the converted table only with
  itself, not bit for bit with the old build. The plan keeps split rows next
  to each other in the old order.
- **Users with version 3 tables made before this spec**: they get the error
  of FR-007. The format is not released, so only users of the
  `loopstructural2` branch have such tables.

## Out of scope

- A change to `GeologicalModel` or the version 1 data columns.
- New vector types (for example a fold axis or a lineation type).
- Other orientation inputs (azimuth and plunge, dip direction). They can be
  added to the import and the export later.
- A change to what a normal, a gradient or a tangent does in the solve.

## Dependencies

- Spec 016: the data table of the recipe model.
- Spec 020: the version 2 to version 3 converter.
- Spec 028: the Python Model object and the command line.
- Spec 031: the recipe builder and the v2 examples. This spec builds on the
  `feat/031-python-recipe-builder` branch, or on `loopstructural2` after
  #29 merges.

## Clarifications

### Session 2026-12-20

- Q: A new spec, or a change to spec 016? A: a new spec, 033.
- Q: The column names? A: `vx vy vz` and `vector_type`.
- Q: Who reads the old columns? A: only the converter.
- Q: How does the builder add vectors? A: both a table with the new columns
  and one setter method for each type.
- Q: Do `strike` and `dip` stay in the table? A: no. The model stores one
  reference to each orientation, the vector, so two forms cannot disagree.
  Strike and dip are an import and an export option only (user).
- Q: What type does the import give, and what happens to `polarity`? A:
  `gradient` unless the user picks another type, as the engine did before;
  the import applies `polarity` to the vector, so no `polarity` column is
  stored (managing session, recommended default).
- Q: Letter case of `vector_type`? A: any case (managing session, recommended
  default).
- Q: A partial vector or an unknown type? A: a load error that names the row
  (managing session, recommended default).
- Q: A new version number for the version 3 format? A: no, because it is not
  released (managing session, recommended default).
- Q: Does the import flip given vectors by `polarity` too? A: yes. The import
  applies `polarity` to every orientation it imports, as version 1
  `ProcessInputData` does, and stores no `polarity` column (user: "polarity
  should be used on import").
- Q: Where is the command-line import? A: an option of the convert command,
  so one place rewrites tables (review, recommended default).
