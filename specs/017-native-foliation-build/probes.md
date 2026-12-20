# Probes: the Python assumptions of the plan (T003)

<!-- Written in ASD-STE100 Simplified Technical English. -->

## Conditions

- Date: 2026-12-09. Branch `feat/017-native-foliation-build`.
- Interpreter: `.venv/bin/python` of this worktree.
- The probe scripts are temporary files. They are not in the repository. Each
  section says what its script does.
- All 4 assumptions are true. No answer changes plan D3, D4 or D7. Section 1
  also records one inexact sentence of D3.

## 1. The rule for a zero vector: true

The rule is the same for the 3 setters (gradient, normal, tangent) and for FDI,
PLI and P2:

| Setter | Rule |
|---|---|
| `set_gradient_constraints` | A row with `norm(v) < 1e-14` is removed. No error. |
| `set_normal_constraints` | A row with `norm(v) < 1e-14` is removed. No error. |
| `set_tangent_constraints` | A row with `norm(v) < 1e-14` is removed. No error. |

- A row with `norm(v) = 1e-14` stays.
- Source: `GradientConstraint.check_shapes` in `constraints.py`
  (`drop_invalid_rows` is True). The three setters use this class
  (`_geological_interpolator.py:424-528`).
- The test is on the world vector, before the change to the local frame.
- The row is not in the data table of the job. This applies to the mesh jobs
  also.
- `_native.py` has a second test (`norm > 0`, gradient and tangent only). It
  removes no more rows. Its comment says that a normal vector of length 0 stays.
  This is not true for data that goes through the setter.

Command: `.venv/bin/python p1.py`. The script gives 6 rows to each setter, with
`|v|` = 0, 1e-15, 0.999e-14, 1e-14, 1e-13 and 1. It also gives weights and
values that are not finite.

Output (the lines for PLI and P2 show the same stored values as FDI):

```text
FDI gradient stored |v| = [1e-14, 1e-13, 1.0]  selected=[0, 1, 2]
FDI normal stored |v| = [1e-14, 1e-13, 1.0]  selected=[0, 1, 2]
FDI tangent stored |v| = [1e-14, 1e-13, 1.0]  selected=[0, 1, 2]
normal weights nan, inf, -inf, 0, -2 -> stored [1.0, 1.0, 1.0, 0.0, -2.0] selected rows [0, 1, 2, 4], weights [3.33.., 3.33.., 3.33.., 6.66..]
inf vector -> stored rows: 1
inequality upper=inf raises ValidationError (Bound values contains 1 non-finite values)
pairs z=inf raises ValidationError (Position (X, Y, Z) contains 1 non-finite values)
```

Other facts for the data rows (D3 step 3):

- A weight that is `+inf` or `-inf` also becomes 1.0, as a NaN weight does.
- A weight of 0 stays in the data table. The selection does not take the row.
- A negative weight stays. The selection takes its absolute value.
- For value, gradient, normal, tangent and interface rows, a row that is not
  finite is removed. For inequality and pair rows, Python gives an error. D3
  says "a row that is not finite is excluded"; this is not true for these 2
  families. (The builder removes NaN rows of all families before the setters,
  so the error occurs for `inf`.)

## 2. Domain growth of a `TetMesh` support: true

Command: `.venv/bin/python p2.py ex_fold_1_foliation an_flat_layers
ex_basic_2_surface_modelling ex_advanced_1_map_foliation
ex_advanced_3_local_weights_a an_dipping_plane rotated_box`. The script does
the 4 steps of D4 with numpy only (no LoopStructural code) from the box and the
settings of the recipe. It compares origin, step and cells with the T002 job.

Output for the PLI case and one FDI case:

```text
ex_fold_1_foliation [tetra_p1] buffer=0.3 nelements=5000
  cells before growth [21, 17, 15]
  D4  origin [-3000.0, -3000.0, -3000.0] step [761.9047619047619, 764.7058823529412, 733.3333333333334] cells [21, 17, 15]
  job origin [-3000.0, -3000.0, -3000.0] step [761.9047619047619, 764.7058823529412, 733.3333333333334] cells [21, 17, 15]
  rel err origin 0.0e+00, step 0.0e+00, cells equal True -> True
an_flat_layers [grid] buffer=0.2 nelements=10000
  cells before growth [25, 25, 17]
  D4  origin [-300.0, -300.0, -300.0] step [56.0, 56.0, 52.94117647058823] cells [29, 29, 21]
  job origin [-300.0, -300.0, -300.0] step [56.0, 56.0, 52.94117647058823] cells [29, 29, 21]
  rel err origin 0.0e+00, step 0.0e+00, cells equal True -> True
```

The other 5 files give the same result (relative error 0, cells equal),
`rotated_box` included.

`TetMesh` and the FDI grid use the same setters of `_structured_grid_3d.py`.
In the `ex_fold_1_foliation` case the growth changes nothing, because its
buffer is 0.3. The FDI cases with buffer 0.2 show the growth.

## 3. `rotation_xy` of an unrotated support: true

The value is the 3 x 3 identity matrix. It is not null and the key is present.

Command: `.venv/bin/python p3.py`. The script builds a small FDI and PLI model,
with an identity and with a 30 degree `local_rotation` in the box, calls
`save_solved_fields` and reads the file.

Output:

```text
FDI unrotated StructuredGrid keys ['support_type', 'origin', 'step_vector', 'nsteps', 'rotation_xy', 'dof'] rotation_xy [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] values float64 metadata U 0 folds {}
PLI unrotated TetMesh (same keys) rotation_xy identity
FDI rotated frame StructuredGrid (same keys) rotation_xy identity
PLI rotated frame TetMesh (same keys) rotation_xy identity
```

A rotation of the box does not change `rotation_xy`. The rotation is in the
local frame, which comes from the recipe.

## 4. `to_dict` of the Python P2 support: true

- `type` is the number 11 (`SupportType.P2UnstructuredTetMesh`).
- Key order: `type, nodes, elements, neighbours, origin, step_vector,
  nsteps_cells`.
- `origin`, `step_vector` and `nsteps_cells` are optional. `to_dict` writes
  them only if the support has a grid description. The Python reader keeps the
  grid only if all 3 are present.
- `type` is necessary.
- `nodes`, `elements` and `neighbours` are necessary to use explicit arrays. If
  one is absent and the 3 grid keys are present, the Python reader makes all
  arrays again from the grid and ignores the arrays of the file.
- Shapes: `nodes` (n, 3) float; `elements` (m, 10) integer; `neighbours` (m, 4)
  integer, -1 for no neighbour.

Command: `.venv/bin/python p4.py`. The script makes a support of 2 x 2 x 2
cells (origin `[0, 10, 20]`, step `[1, 2, 3]`), writes
`packages/loop_model_core/tests/data/instructions/p2_support.json` with
`json.dumps(support.to_dict(), default=np.ndarray.tolist)` (as
`_recipe_io.py:237`), then reads it with 1 key removed each time.

Output:

```text
keys ['type', 'nodes', 'elements', 'neighbours', 'origin', 'step_vector', 'nsteps_cells'] type 11
shapes {'nodes': (117, 3), 'elements': (40, 10), 'neighbours': (40, 4), 'origin': (3,), 'step_vector': (3,), 'nsteps_cells': (3,)}
neighbours min/max -1 39
all keys: loads, nodes/elements equal=True, has origin=True
no grid keys: loads, nodes/elements equal=True, has origin=False
no type: ValueError: No support type specified
no nodes / no elements / no neighbours: loads (made again from the grid), has origin=True
no origin / no step_vector / no nsteps_cells: loads from the arrays, has origin=False
renumbered arrays kept: True
renumbered, no neighbours: arrays kept: False
```

## Correction after the review of wave 3

This replaces what section 1 says about inequality and pair rows. A row is in the inequality family only if `l` and `u` are not NaN, and in the pair family only if `pair_id` is not NaN; a row that is not a member is not an excluded row. A member row with a position that is not finite, or an infinite `l`, `u` or `pair_id`, or `l >= u`, gives an `Instructions` error. The builder removes rows on the family columns only (`_geological_feature_builder.py:349-357`), not on the position; `constraints.py` then raises for a position that is not finite.
