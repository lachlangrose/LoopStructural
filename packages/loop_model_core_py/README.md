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
