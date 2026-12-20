# loop-interpolation-core

## Purpose

This package is the native core of the low-memory interpolator. It is a
Python extension module, built with maturin. It is named
`loop_interpolation_core` on import. The package solves the finite
difference interpolation problem without building the sparse constraint
rows in Python.

The package is optional. The `loop-interpolation` package works without it.

## Specification

The requirements and the design are in
[specs/001-low-memory-interpolator/spec.md](../../specs/001-low-memory-interpolator/spec.md).

## Forms

The crate builds in three forms:

- Rust library (rlib). Use it from other Rust crates.
- Python module (PyO3). It uses the abi3 stable ABI, so one wheel works for
  Python 3.9 and later.
- Browser module (wasm-bindgen). It runs in a Web Worker. The worker code is
  in `web/`.

## Feature flags

| Feature | Effect |
|---|---|
| `parallel` | Uses rayon threads. Off for cargo by default. On for the Python wheel. |

With no feature, the code runs on one thread and has no dependency. The
Python binding is in `packages/loop_interpolation_core_py`. The browser
binding is in `packages/loop_interpolation_core_wasm`.

## Build commands

### Python module

```text
pip install maturin
maturin develop --release -m packages/loop_interpolation_core_py/Cargo.toml
```

The binding crate turns on the feature `parallel` of this crate.

### Browser module

```text
bash packages/loop_interpolation_core_wasm/scripts/build_wasm.sh
```

You need these tools:

- The `wasm32-unknown-unknown` Rust target.
- A `wasm-bindgen` CLI with the same version as the `wasm-bindgen` crate in
  `Cargo.lock`. The script stops if the versions differ.
- `wasm-opt` is optional. If it is missing, the script skips this step.

The script writes the output to `packages/loop_interpolation_core_wasm/pkg/`.

### Tests and lint

Run these commands from `packages/loop_interpolation_core`:

```text
cargo test --release
cargo test --release --features parallel

cargo clippy --all-targets -- -D warnings
```

To run the browser tests:

```text
npm --prefix packages/loop_interpolation_core_wasm/tests_web ci
npm --prefix packages/loop_interpolation_core_wasm/tests_web test
```

## Sparse problem

`SparseProblem` is a weighted linear least-squares problem with free
sparse rows. It minimises `sum_r (w_r (a_r . x - b_r))^2 + ridge^2 |x|^2`.
It is for supports that are not structured grids, for example a tetrahedral
mesh. The crate has no mesh code. The caller makes the rows.

```rust
let mut p = SparseProblem::new(dof)?;
p.add_rows("name", width, &cols, &coefs, &rhs, &weights)?;
let (x, report) = p.solve(&settings)?;
```

- `add_rows` drops a row with a value that is not finite and adds a
  warning. It divides a row by its norm. A column that is `dof` or more
  gives an `InvalidInput` error that names the row.
- `solve` uses the preconditioned CG solver with a Jacobi preconditioner.
  `Precision::F32` is not supported.
- `set_ridge_factor` and `set_start` change the ridge and the start vector.

## Mesh methods

The mesh methods solve the interpolation problem on a tetrahedral mesh.
The PLI method (`pli`) needs a P1 mesh with 4 nodes for each element. The
P2 method (`p2`) needs a P2 mesh with 10 nodes for each element. The mesh
comes from spec 014. Both methods implement `Interpolator`.

Get a method from `StandardFactory`. The factory checks that the mesh order
fits the method name.

| Setting | Methods | Default | Effect |
|---|---|---|---|
| `tol` | PLI, P2 | `1e-8` | Tolerance of the solver. |
| `max_iter` | PLI, P2 | `5000` | Maximum number of solver iterations. |
| `ridge_factor` | PLI, P2 | `1e-8` | Ridge factor. The default is the default of `SparseProblem`. |
| `regularisation` | PLI, P2 | `0.1` | Weight of the continuity rows. Zero gives no regularisation rows. |
| `steepness_weight` | P2 | `0.01` | Weight of the steepness rows. |
| `sample_rule` | P2 | `gauss4` | Sample points in each element: `centroid` (one point) or `gauss4` (four Gauss points). |

These settings are not supported: `precision` and `constant_norm_iterations`
give `UnsupportedSetting`. `constant_norm` gives `UnsupportedSetting` for
`true`. It accepts `false` and has no effect.

Observations, evaluation points, results and observation direction vectors
are in the local frame of the support. Only the support constraints use the
world frame. A point outside the mesh gives NaN.

```rust
use loop_common_core::factory::{MethodFactory, SupportSpec};
use loop_common_core::observation::Observation;
use loop_interpolation_core::StandardFactory;

// mesh: Arc<TetraSupport>, built as in spec 014
let mut method = StandardFactory.create("pli", &SupportSpec::Tetra(mesh))?;
method.add_observation(Observation::Value { points, values, weights })?;
method.solve()?;
let v = method.evaluate(&query_points)?;
```

## Contract

- Inputs are flat arrays. Points are stored as 3n values, one x, y, z set
  for each point.
- The grid uses grid coordinates only. The grid has no rotation. The caller
  transforms the coordinates.
- Node order is x fastest.
- Errors name the constraint that failed. For example, `value[3]`.
- A solve is a session. You step the session to advance the solve. To cancel
  it, drop the session.
- The memory estimate is available before the solve.
- Set `budget_bytes` to limit the memory of a solve.

## Differences from loop-rs

- Grid rotation is removed. The functions `rotation`, `to_local` and
  `direction_to_local` are not in this crate. The `serde` feature is also
  removed.
- Solve sessions replace the closure-style solvers. A session has step and
  cancel.
- Memory tracking is new. The crate uses `try_reserve`, a byte budget and a
  memory estimate.
- Curvature rows are added only at nodes that are interior on all three
  axes. The border rows are centred second derivatives `[1, -2, 1]` on
  layers 1 and n-2. The gradient strike and dip basis is the Python
  strike and dip basis. So the field equals the field of the Python matrix
  solver.
- Only the ADMM solver is in this crate. There is no active-set solver and
  no hybrid solver. A feasibility check runs before the solve. The solver
  stops when the violation is at most 1e-4 of the field range.
- Single precision (`f32`) is available. The residual check runs in double
  precision.

## Measured values

- Memory: 63 bytes per node for R1, a 100 x 100 x 100 grid with 2000 value
  rows and 500 gradient rows. The value is the peak heap size divided by
  the number of nodes. It does not include the copy of the field that goes
  to JavaScript, which takes 8 bytes per node.
- Comparison with the Python matrix solver on a 100 x 100 x 100 grid: the
  native solver uses 84 MB where the matrix solver uses 2445 MB (29 times
  less). On one thread it is 10 to 30 percent slower. With the `parallel`
  feature (the default of the Python wheel) it is about 3 times faster. The
  numbers are in `specs/001-low-memory-interpolator/measurements.md`.
- Browser size: the gzip size of the `.wasm` file is about 92 KB. The
  limit is 2 MB.

## Source

Source: loop-rs crates/interpolation-fd, commit bff51342da8ebff7ca3c87e07c1d4fbd31279c8b, branch lachlan/drillhole

## Fault kernel

The fault kernel is in the package `packages/loop_model_core`.
