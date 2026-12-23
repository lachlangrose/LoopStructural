"""Compare the coarse-to-fine FDI solve with a plain solve, on fields with a known formula.

Each case samples a formula at data points and solves the grid with 1 (plain) to
``--levels`` grids. The table gives, for each solve:

* ``iters``: iterations on the finest grid.
* ``work``: iterations x nodes, added over all grids, divided by the value of the
  plain solve. It does not depend on the load of the computer.
* ``time``: shortest wall time of the whole solve, with the coarse grids.
* ``rmse``: difference from the formula at the nodes, divided by the range of
  the formula. This is the error of the model.
* ``solver``: largest difference from a plain solve with a very small tolerance,
  divided by the range. This is the part of the error that the solver makes.

Run: ``python -m benchmarks.multigrid.run [--nodes 33 65] [--tol 1e-6 1e-8] [--levels 5]``.
The number of nodes must be 1 more than a multiple of 2 ** (levels - 1).
"""

# ruff: noqa: ANN001, ANN201, ANN202, D103, D401  (a measurement script)

from __future__ import annotations

import argparse
from time import perf_counter

import numpy as np
from loop_interpolation_core import Interpolator

REFERENCE_TOL = 1e-10
REFERENCE_ADMM_TOL = 1e-6
MIN_COARSE_CELLS = 4  # As in fdi_method.rs.


def plane(p):
    """A dipping plane. It has no curvature, so it is the exact solution of the FDI problem."""
    n = np.array([0.3, 0.2, 0.9])
    return p @ n, np.tile(n, (len(p), 1))


def fold(p):
    """Horizontal layers that are folded with a sine."""
    k = 2 * np.pi
    f = p[:, 2] + 0.1 * np.sin(k * p[:, 0])
    return f, np.column_stack([0.1 * k * np.cos(k * p[:, 0]), 0 * f, 1 + 0 * f])


def dome(p):
    """Spheres around a point below the model."""
    d = p - np.array([0.5, 0.5, -0.5])
    r = np.linalg.norm(d, axis=1)
    return r, d / r[:, None]


def _dense(m, field, rng):
    p = rng.uniform(0, 1, (2000, 3))
    m.add_observation("value", points=p, values=field(p)[0], weights=np.ones(len(p)))
    p = rng.uniform(0, 1, (200, 3))
    m.add_observation("gradient", points=p, vectors=field(p)[1], weights=np.ones(len(p)))


def _sparse(m, field, rng):
    p = rng.uniform(0, 1, (30, 3))
    m.add_observation("value", points=p, values=field(p)[0], weights=np.ones(len(p)))
    p = rng.uniform(0, 1, (10, 3))
    m.add_observation("normal", points=p, vectors=field(p)[1], weights=np.ones(len(p)))


def _surface(m, field, rng):
    """Data on the map surface only, as in most geological models."""
    p = rng.uniform(0, 1, (300, 3))
    p[:, 2] = 0.9
    m.add_observation("value", points=p, values=field(p)[0], weights=np.ones(len(p)))
    m.add_observation("normal", points=p[:50], vectors=field(p[:50])[1], weights=np.ones(50))


def _bounds(m, field, rng):
    """Values and bounds (ADMM). The formula satisfies all bounds."""
    _sparse(m, field, rng)
    p = rng.uniform(0, 1, (200, 3))
    f = field(p)[0]
    m.add_observation("value_bound", points=p, lower=f - 0.01, upper=f + 0.01, weights=np.ones(200))


def _pairs(m, field, rng):
    """Few values and the order of 100 pairs of points (ADMM), as from a stratigraphic column."""
    p = rng.uniform(0, 1, (8, 3))
    m.add_observation("value", points=p, values=field(p)[0], weights=np.ones(len(p)))
    pair = rng.uniform(0, 1, (100, 2, 3))
    f = field(pair.reshape(-1, 3))[0].reshape(100, 2)
    a, b = (
        np.take_along_axis(pair, k[:, None, None], axis=1)[:, 0] for k in (f.argmax(1), f.argmin(1))
    )
    lower = 0.8 * np.ptp(f, axis=1)
    m.add_observation(
        "pair_bound",
        points_a=a,
        points_b=b,
        lower=lower,
        upper=lower + np.inf,
        weights=np.ones(100),
    )


CASES = {
    "plane, sparse": (plane, _sparse),
    "fold, dense": (fold, _dense),
    "fold, sparse": (fold, _sparse),
    "dome, surface": (dome, _surface),
    "dome, bounds": (dome, _bounds),
    "fold, pairs": (fold, _pairs),
}


def solve(case, nodes, tol, levels, admm_tol=None):
    """Solve one case. Return the node values, the report and the time in seconds."""
    field, data = CASES[case]
    m = Interpolator.from_grid([0.0] * 3, [nodes] * 3, [1 / (nodes - 1)] * 3)
    data(m, field, np.random.default_rng(0))
    m.set_setting("tol", tol)
    m.set_setting("max_iter", 10 * nodes**3)
    m.set_setting("multigrid_levels", levels)
    if admm_tol:
        m.set_setting("admm_abs_tol", admm_tol)
        m.set_setting("admm_rel_tol", admm_tol)
    start = perf_counter()
    report = m.solve()
    return m.values(), report, perf_counter() - start


def work(case, nodes, tol, levels, iterations):
    """Return iterations x nodes over all grids. A coarse grid is a solve with fewer levels."""
    total = iterations * nodes**3
    while levels > 1 and (nodes - 1) // 2 >= MIN_COARSE_CELLS:
        nodes, levels = (nodes - 1) // 2 + 1, levels - 1
        total += solve(case, nodes, tol, levels)[1]["iterations"] * nodes**3
    return total


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--nodes", type=int, nargs="+", default=[33])
    parser.add_argument("--tol", type=float, nargs="+", default=[1e-6, 1e-8])
    parser.add_argument("--levels", type=int, default=5)
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--cases", nargs="+", default=list(CASES), choices=list(CASES))
    args = parser.parse_args(argv)

    print(
        f"{'case':<14}{'nodes':>6}{'tol':>7}{'levels':>7}{'iters':>7}{'work':>6}"
        f"{'time s':>9}{'rmse':>10}{'solver':>9}"
    )
    for case in args.cases:
        for nodes in args.nodes:
            axis = np.linspace(0, 1, nodes)
            z, y, x = np.meshgrid(axis, axis, axis, indexing="ij")
            truth = CASES[case][0](np.column_stack([x.ravel(), y.ravel(), z.ravel()]))[0]
            span = np.ptp(truth)
            reference = solve(case, nodes, REFERENCE_TOL, 1, REFERENCE_ADMM_TOL)[0]
            for tol in args.tol:
                plain = None
                for levels in range(1, args.levels + 1):
                    runs = [solve(case, nodes, tol, levels) for _ in range(args.repeat)]
                    values, report, _ = runs[0]
                    cost = work(case, nodes, tol, levels, report["iterations"])
                    plain = plain or cost
                    rmse = np.sqrt(np.mean((values - truth) ** 2)) / span
                    solver = np.abs(values - reference).max() / span
                    print(
                        f"{case:<14}{nodes:>6}{tol:>7.0e}{levels:>7}{report['iterations']:>7}"
                        f"{cost / plain:>6.2f}{min(r[2] for r in runs):>9.3f}{rmse:>10.2e}"
                        f"{solver:>9.0e}{'' if report['converged'] else '  NOT CONVERGED'}",
                        flush=True,
                    )


if __name__ == "__main__":
    main()
