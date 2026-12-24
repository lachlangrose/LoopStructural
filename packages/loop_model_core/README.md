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

## Native model

The class `NativeModel` evaluates a whole built model. It has these
methods and attributes:

```python
class NativeModel:                               # frozen
    def __init__(self, spec: dict) -> None: ...  # ValueError for a bad spec
    def updated(self, changes: dict) -> "NativeModel": ...
    fault_count: int
    feature_count: int
    def feature_values(self, feature: int, points: np.ndarray, threads: int) -> np.ndarray: ...
    def feature_gradients(self, feature: int, points: np.ndarray, scale: float, threads: int
                          ) -> tuple[np.ndarray, int]: ...
    def model_ids(self, points: np.ndarray, threads: int) -> np.ndarray: ...
    def model_gradients(self, points: np.ndarray, scale: float, threads: int) -> np.ndarray: ...
```

The version of the model is `NATIVE_MODEL_VERSION = 2`. The spec dict has its own `"version": 1`.

A `NativeModel` is read only. Its spec dict has these keys:

```json
{
  "version": 1,
  "block": {"side_epsilon": 1e-9, "extension": "smooth", "exact": 1.0, "limit": 2.0, "step": 0.1},
  "bounds": {"origin": [0, 0, 0], "maximum": [1000, 1000, 500]},
  "faults": [ "<fault dict, as in the fault kernel>" ],
  "features": [
    {"name": "strati", "field": "<grid dict, as in the fault kernel>", "faults": [3, 0, 1], "regions": ["<region dict>"]},
    null
  ],
  "groups": [ {"feature": 0, "units": [[0.0, 100.0, 1], [100.0, 200.0, 2]]}, {"feature": null, "units": []} ]
}
```

The method `updated` returns a new snapshot. It does not change the
original. The new snapshot shares the parts that did not change. The
argument is a dict with these optional keys: `faults`, `features`,
`groups` and `bounds`. A fault index in the new dicts must be below the
new `fault_count`. Otherwise `updated` raises `ValueError`.

LoopStructural makes a `NativeModel` from the built Python model. The
switch is `LoopStructuralConfig.native_model` or the environment
variable `LOOPSTRUCTURAL_NATIVE_MODEL`.

## Native build

The method `build_features` solves the interpolation of many features in
one call. It does not call Python for each feature. The crate depends on
the Rust library `loop-interpolation-core` and calls its solver directly.

```python
class NativeModel:
    def build_features(self, jobs: list[dict], faults: list[dict], threads: int
                       ) -> tuple["NativeModel", list[dict]]: ...
    def restore(self, order: list[int], points: np.ndarray, reverse: bool,
                sides: list[int], restored: list[bool], threads: int) -> np.ndarray: ...
    def feature_values(self, feature, points, threads, sides=None, restored=None): ...
    def feature_gradients(self, feature, points, scale, threads, sides=None, restored=None): ...
```

`build_features` returns a new snapshot and one report dict for each job.
The original snapshot does not change. It releases the GIL. A bad job
raises `ValueError`. A failed solve raises `RuntimeError`. Both messages
have the job name.

A job dict has these keys:

```json
{
  "target": {"feature": 3},
  "name": "strati",
  "grid": {"origin": [0,0,0], "nsteps": [41,41,21], "step_vector": [25,25,25],
           "local_origin": null, "local_rotation": null},
  "faults": [0, 2],
  "vector_faults": [2, 0],
  "data": {"value": "<float64 (n, 5)>", "gradient": "<float64 (n, 7)>", "...": "..."},
  "inputs": "<row indices, core weights and settings>",
  "orthogonal": [],
  "equality": [],
  "warm_start": true,
  "feature": {"faults": [0, 2], "regions": []}
}
```

`target` is `{"feature": i}` or `{"fault": k, "coordinate": c}`. A report
dict has `target`, `name`, `converged`, `iterations`, `residual`,
`warm_start`, `seconds`, `warnings`, `excluded`, `data` and `values`.

`restore` moves points through the faults of `order`. `sides` uses the
codes `2` (free), `0` (absent), `1` (hanging) and `-1` (foot). `None`
means free and not restored.

LoopStructural uses `build_features` automatically when the native model
is on. Python sets up each feature. A feature that the native build does
not support uses the Python build. LoopStructural logs one warning for
each feature and setting.

## Meshes and folds

`NATIVE_MODEL_VERSION` is 3. The native build also solves features on a
tetrahedral mesh (P1 or P2) and folded features (fold frame, fold
rotation angle profiles, fold axis). The solver for the mesh rows is
`SparseProblem` of `loop-interpolation-core`.

A field of a feature can be a grid dict or a support dict. A support dict
has these keys:

```json
{
  "order": 1,
  "nodes": "<float64 (n, 3), local>",
  "elements": "<int64 (m, 4 or 10)>",
  "search": {"cells": {"origin": [0,0,0], "nsteps_cells": [20,20,10], "step_vector": [50,50,50]}},
  "faces": {"pairs": "<int64 (k, 2)>", "nodes": "<int64 (k, 3)>",
            "normals": "<float64 (k, 3)>", "quadrature": null},
  "local_origin": null,
  "local_rotation": null
}
```

`order` is 1 or 2. `elements` has width 4 for P1 and 10 for P2. `search`
has one key: `cells` (P1) or `buckets` (P2). A field dict for evaluation
only has `"faces": null` and the key `values`, a `float64 (n_nodes,)`
array of the solved field.

A job dict has the new keys `data_restored` (default false) and `mesh`.
`mesh` has `support` (the support dict), `weights` and, for a folded
feature, `fold`. A fold dict is a closed dict:

```json
{
  "frame": [{"feature": 4}, {"feature": 5}],
  "scale": [2.5, 2.5],
  "axis": {"constant": [0.0, 1.0, 0.0]},
  "limb": {"type": "FOURIER_SERIES", "c0": 0.1, "c1": 0.2, "c2": 0.9, "w": 400.0},
  "invert_norm": false,
  "weights": {"orientation": 10.0, "axis": 10.0, "normalisation": 1.0,
              "norm": -1.0, "regularisation": [0.1, 0.01, 0.01],
              "alignment": "warn", "sample_rule": "gauss4"}
}
```

`axis` is `{"constant": [...]}` or `{"rotation": <profile dict>}`. A key
that is not known raises `ValueError` with the key name.

A feature that the native build does not support uses the Python build.
This includes regions, inequality data, interface data, a constant fold
normal, a plain P2 interpolator and a fault frame on a mesh.

## Recipe version 3

A recipe of version 3 describes a model and its geological history. The
model reads and saves version 3 only.

The recipe has these parts:

- `model.history`: the events of the model. The list is ordered from the
  oldest event to the newest event. Each event has a `kind`:
  - `basement`: the basement of the model.
  - `unit`: a stratigraphic unit.
  - `unconformity`: an unconformity. Its `type` is `erode` or `onlap`. Only an
    `erode` can have a `truncates` list.
  - `fault`: a fault.
  - `fold`: a fold.
  - `intrusion`: an intrusion.
- `features`: the features that the recipe declares.
- The group block. It has these keys: `name`, `feature`, `settings`,
  `mode`, `base_value` and `exclude`.
- The observation columns. Each observation has these columns: `unit`
  and `kind`. The `kind` is one of `top`, `base`, `inside`, `orientation`,
  `thickness` or `value`.

The recipe has two modes for the observations: values mode and interfaces
mode.

### The size of the grid

The grid of a foliation is the model box with its `buffer`. Then it grows to hold the model
box plus `domain_buffer` times the longest side. The default of the setting
`domain_buffer` is 0.3, which is the growth of the Python package. `nelements` is the
number of cells before this growth. With `"domain_buffer": 0`, a cube of 1000 m with 8000
cells and `"buffer": 0` has 9,261 nodes and not 42,875. The grid of a faulted feature
always holds the restored points of the model box. A fault, a domain fault and a folded P2
feature do not have this setting.

### Move the solved fields as bytes

`Model::fields_bytes` gives the solved fields with no file. `Model::from_recipe_and_fields`
makes a model from the text of `Model::recipe_json` and these bytes, with no solve. The
package `loop_model_core_wasm` uses these functions in a browser.

### Convert a version 2 recipe

To convert a version 2 recipe to version 3, run this command in the
package folder:

```
cargo run --release --example convert_recipe -- <v2 recipe> <v3 recipe> [--accept-differences] [--scalar-frames]
```

The converted recipe uses the default frame model, so the engine builds the faults and
the fold frames again. To keep their solved fields, use `--scalar-frames`. It sets
`frame_model: scalar` in the version 3 recipe.

The converter prints notes. It writes the version 3 recipe. Then it runs
a relation check (R9). The exit codes are:

- `0`: the conversion is complete.
- `1`: the relation check found a difference, and `--accept-differences`
  is not given.
- `2`: an error.

If the model gets a version 2 recipe, it fails with
`RecipeVersion { found: 2, supported: 3 }`.
