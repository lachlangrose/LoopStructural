# loop-model-core

Native (Rust) model evaluation for LoopStructural.

## Fault kernel

The fault kernel restores points through the faults of a LoopStructural
feature. It also evaluates values and gradients. LoopStructural uses it
automatically. Install it with `pip install loopstructural[native]`.

The kernel version is `FAULT_KERNEL_VERSION = 1`. If the version does not
match, LoopStructural logs one warning and uses the Python path.

The classes are `FaultChain` (`restore`, `frame_value`, `feature_gradient`)
and `GridField` (`values`, `gradients`).

The native path is on by default. The switch is
`LoopStructuralConfig.native_faults`. It wins over the environment variable
`LOOPSTRUCTURAL_NATIVE_FAULTS=0`.

The kernel releases the Python GIL and uses a thread pool. Set
`LoopStructuralConfig.native_threads` to the thread count. `None` or `0`
uses all cores.

For the spec dict, see [specs/007-native-fault-kernel/plan.md](../../specs/007-native-fault-kernel/plan.md) (D2b).

Individual FDI, PLI, and P2 interpolators can use the shared Rust solver
through [`loop_interpolation_core`](../loop_interpolation_core_py/README.md).

## The `Model` class

`loop_model_core.Model` is one engine model. It builds, edits and evaluates a
version 3 recipe in Rust. `ENGINE_VERSION` is the version of the engine
interface. `Model()` raises `TypeError`. Make a model with `Model.from_file`,
`Model.from_text` or `Model.from_dict`. A model cannot be copied or pickled.

| Member | Use |
|---|---|
| `Model.from_file(path, solved_fields=True, threads=1)` | Load a recipe file. It reads the solved fields next to the recipe, if they exist. |
| `update(progress=None)` | Build the stale features. Return the report as a dict. |
| `edit(kind, **args)` | Edit the model. Return the effect on each feature. |
| `evaluate`, `gradients`, `unit_ids`, `displacement` | Evaluate at points of shape (N, 3). |
| `save(path, fields=True)` | Save the recipe, the data and the solved fields. |
| `isosurfaces`, `stratigraphic_surfaces`, `fault_surfaces`, `block_model` | Make surfaces and a block model. |
| `recipe`, `history`, `stale`, `revision`, `boundary_values` | Read the state. |
| `progress()`, `cancel()` | Read the state of a running update. Stop it. |

```python
import loop_model_core as lm
import numpy as np

model = lm.Model.from_file("model.yaml", threads=4)
report = model.update(progress=lambda event: print(event["feature"], event["stage"]))
points = np.array([[100.0, 200.0, 50.0], [120.0, 210.0, 40.0]])
values = model.evaluate("strati", points)
model.edit("data", feature="strati", add={
    "X": [110.0], "Y": [205.0], "Z": [45.0], "val": [0.5], "feature_name": ["strati"],
})
model.update()
model.save("model_v2.yaml")
```

For a feature on a large grid (FDI), the setting
`solver_kwargs={"preconditioner": "multigrid"}` makes the solve much faster. It needs
about 200 more bytes for each node.

An edit table goes as `add=` for the kind `data`, and as `data=` for `add_feature`
and for a history `insert`. A table is a dict of arrays or a pandas table.
A NaN in a recipe or edit argument raises `ValueError`.

The progress function gets a dict with `feature`, `stage`, `index` and `seconds`.
A call to a model member from inside the progress function raises `RuntimeError`.
Only `progress()` and `cancel()` work there.

### Errors

All errors of the engine are subclasses of `EngineError`: `RecipeError`,
`RecipeVersionError`, `NoCallbackError`, `CallbackError`, `UnknownFeatureError`,
`DataError`, `EditError`, `InUseError`, `InstructionsError`,
`UnsupportedEventsError`, `NoConvergenceError`, `PendingEditsError`, `BlockedError`,
`CoreError`, `BuildError`, `CancelledError` and `EnginePanicError`. The text of an
error is the text of the engine.

## Build a recipe in Python

`loop_model_core.RecipeBuilder` writes a version 3 recipe. Give it the box,
the table and the features. Then call `build()` to get a `Model`.

```python
import numpy as np
from loop_model_core import RecipeBuilder

nan = float("nan")
table = {
    "X": [100.0, 900.0, 500.0, 500.0, 500.0, 500.0],
    "Y": [100.0, 900.0, 500.0, 100.0, 900.0, 500.0],
    "Z": [100.0, 100.0, 150.0, 200.0, 300.0, 250.0],
    "feature_name": ["s", "s", "s", "f", "f", "f"],
    "val": [0.0, 0.0, nan, 0.0, 0.0, nan],
    "vx": [nan, nan, 0.0, nan, nan, 1.0],
    "vy": [nan, nan, 0.0, nan, nan, 0.0],
    "vz": [nan, nan, 1.0, nan, nan, 0.0],
    "vector_type": [None, None, "normal", None, None, "normal"],
}
b = RecipeBuilder((0, 0, 0), (1000, 1000, 500), nsteps=(20, 20, 10), data=table)
b.add_foliation("s", units=[{"name": "a", "thickness": 100.0}, "b"])
b.add_fault("f", 100, fault_center=[500, 500, 250], major_axis=1000,
            minor_axis=300, intermediate_axis=500, fault_slip_vector=[0, 0, -1])
model = b.build()
points = np.array([[100.0, 100.0, 100.0], [500.0, 500.0, 200.0], [800.0, 300.0, 400.0]])
print(model.evaluate("s", points))
```

A vector row has the columns `vx`, `vy`, `vz` and `vector_type` (`normal`,
`gradient` or `tangent`). A row with no `vector_type` is a normal. A table with
the columns of the version 2 (`nx`, `gx`, `strike`, `dip`, `polarity`) is
refused. `RecipeBuilder.import_orientations(table, vector_type="gradient")`
changes such a table to the new columns. The setters `add_normals`,
`add_gradients` and `add_tangents` add vector rows to a feature that is added
already:

```python
b.add_gradients("s", [[500.0, 500.0, 200.0]], [[0.0, 0.0, 1.0]], weights=[2.0])
```

Follow these rules:

- Call the `add_*` methods in order, oldest first.
- A fault displaces the features that are added before it.
- `add_unconformity` and `add_onlap_unconformity` need a foliation that has `units`.
- `to_dict()` returns the recipe. `save(path)` writes the recipe to a file.
- `check()` loads the recipe in the engine. It does not solve the model.

## Frame model and start surface

A version 3 recipe has two optional keys for frames:

- `model.frame_model`: `direction_distance` (the default) or `scalar` (the old model). `RecipeBuilder(..., frame_model=...)` sets this key.
- `settings.start_surface` of a fold frame or a folded fold frame: `{point: [x, y, z], normal: [x, y, z]}`. It is the plane where coordinate 1 is 0, in world coordinates. Pass it as the keyword `start_surface=` of `add_fold_frame` or `add_folded_fold_frame`.

If you do not give `start_surface`, the engine uses the plane through the centre of the model box, with the fold axis as its normal. The engine then removes the median offset of the value data of coordinate 1 and reports it.

## The command `loop-model`

The wheel puts the command `loop-model` on the path. It runs the command line of
[`loop_model_cli`](../loop_model_cli/README.md) in the same process, with no
second program. The commands are `build`, `evaluate` and `convert`. Ctrl-C stops
a build and gives exit code 130.

```text
loop-model build model.yaml --out result --surfaces
```

## Which one to use

- Use `GeologicalModel` for 1.x scripts and for the features that the engine does
  not support. `GeologicalModel` does not change.
- Use `Model` for version 3 recipes on the engine.

The package does not export `NativeModel` or `NATIVE_MODEL_VERSION`. The native
path of `GeologicalModel` stays off.
