# loop_interpolation_core_py

Python bindings (PyO3) for the crate `loop-interpolation-core`.
The Python module name is `loop_interpolation_core`.
Build and install it with `maturin develop --release -m packages/loop_interpolation_core_py/Cargo.toml`.

`Interpolator` fits and evaluates FDI, PLI, and P2 fields directly from Python.
The existing `loop_interpolation` classes also use this binding when
`solve_system(solver="native")` is selected. Set `interpolator.solver = "native"`
before `setup_interpolator()` to skip building the Python sparse system.
Native P1 assembles a sparse normal matrix, including for solves with
inequality bounds.

```python
import numpy as np
from loop_interpolation_core import Interpolator

nodes = np.array([[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]])
tetrahedra = np.array([[0, 1, 2, 3]])

# Choose a grid for FDI or tetrahedra for PLI and P2.
fdi = Interpolator.from_grid(origin=(0., 0., 0.), counts=(5, 5, 5), step=(0.25, 0.25, 0.25))
pli = Interpolator.from_mesh("pli", nodes, tetrahedra)
p2 = Interpolator.from_mesh("p2", nodes, tetrahedra)

query = np.array([[0.1, 0.2, 0.3]])
for method in (fdi, pli, p2):
    method.add_observation("value", points=nodes, values=nodes[:, 2], weights=np.ones(4))
    method.add_observation(
        "normal", points=nodes, vectors=np.tile([0., 0., 1.], (4, 1)), weights=np.ones(4)
    )
    report = method.solve()
    print(method.capabilities()["method"], report["converged"], method.evaluate(query))
    print(method.evaluate_gradient(query))
```

Grid counts are node counts. Mesh nodes are an `(n, 3)` NumPy array of
`float64` coordinates. Connectivity is a sequence of rows of zero-based node
indices. PLI takes four corner indices per tetrahedron. P2 generates edge
midpoints from four-corner connectivity or accepts ten-node connectivity.
For ten-node elements, give the four corners followed by the edge nodes for
corner pairs `(2, 3), (0, 3), (0, 1), (1, 2), (1, 3), (0, 2)`.

`capabilities()` lists the observations, support constraints, and settings
accepted by the method. Use `set_setting(name, value)` to configure it and
`set_start(x0)` to provide a warm start. `solve()` returns a report with
convergence information and any dropped support locations. `values()` returns
one solution value per degree of freedom. Subsequent solves can start from the
previous solution.

For FDI, `set_setting("preconditioner", "multigrid")` uses a V-cycle in place of the
diagonal. Large grids then solve much faster, with about 200 more bytes for each node.

FDI raises `ValueError` if an evaluation point is outside the grid. PLI and P2
return `NaN` at points outside the mesh.

Observation arrays are NumPy `float64` arrays. Points and vectors can have shape
`(n, 3)` or be flat. Each other array has one entry per observation.

| Observation | Keyword arguments |
| --- | --- |
| `value` | `points`, `values`, `weights` |
| `gradient`, `normal`, `tangent` | `points`, `vectors`, `weights` |
| `interface` | `points`, `ids`, scalar `weight` |
| `value_bound` | `points`, `lower`, `upper`, `weights` |
| `pair_bound` | `points_a`, `points_b`, `lower`, `upper`, `weights` |

`add_support_constraint(kind, weight=..., **data)` takes callbacks that receive
world coordinates in an `(n, 3)` NumPy array during a solve. Each callback
returns a NumPy array with one result per point.

| Support constraint | Keyword arguments in addition to `weight` |
| --- | --- |
| `fixed_values` | `reference` returns `float64` values, `region` returns booleans, and optional `scale` defaults to 1 |
| `gradient_orthogonal`, `gradient_norm` | `vectors` returns `float64` vectors |
| `directional_regularisation` | `directions` returns `float64` vectors |
