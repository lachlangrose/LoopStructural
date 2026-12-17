"""Measurements for ``docs/investigations/frame-direction-distance/REPORT.md``.

Run from the repository root, with one or more experiment names::

    python -m scripts.validation.direction_distance methods weights

Each experiment writes one CSV file to the ``results`` folder of the report.
"""

from __future__ import annotations

import csv
from pathlib import Path
import time

import numpy as np

from .cases import CASES, Concentric, CurvedFault, Similar, project, unit
from .methods import (
    make_interpolator,
    metrics,
    solve_direct,
    solve_least_squares,
    solve_traced_grid,
    solve_upwind,
    trace,
)

OUT = Path("docs/investigations/frame-direction-distance/results")
REGISTRY = {}


def experiment(function):
    REGISTRY[function.__name__] = function
    return function


def write(name, rows):
    OUT.mkdir(parents=True, exist_ok=True)
    keys = list(dict.fromkeys(k for r in rows for k in r))
    with open(OUT / f"{name}.csv", "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=keys, restval="")
        writer.writeheader()
        for r in rows:
            writer.writerow({k: f"{v:.6g}" if isinstance(v, float) else v for k, v in r.items()})
    print(f"wrote {OUT / name}.csv, {len(rows)} rows", flush=True)


def show(row):
    print(
        "  ".join(f"{k}={v:.4g}" if isinstance(v, float) else f"{k}={v}" for k, v in row.items()),
        flush=True,
    )


# ---------------------------------------------------------------- shared parts


def fit_f0(case, n_data=300, seed=0, cells=None, noise=0.0):
    """FDI field of ``f0`` from values at random points."""
    rng = np.random.default_rng(seed)
    p = rng.uniform(case.lo, case.hi, (n_data, 3))
    field = make_interpolator("FDI", case.lo, case.hi, case.cells if cells is None else cells)
    values = case.f0(p) + noise * rng.standard_normal(n_data)
    field.set_value_constraints(np.c_[p, values, np.ones(n_data)])
    field.setup_interpolator()
    solve_direct(field)
    return field


def clipped(case, function):
    """Evaluate ``function`` at points moved into the box, so that stages of a step have a value."""
    margin = 1e-6 * (case.hi - case.lo)
    return lambda p: function(np.clip(p, case.lo + margin, case.hi - margin))


def direction_from(case, f0_field, heading_fn, min_sine=0.0):
    """``t = normalise((I - n0 n0^T) g)`` from an interpolated ``f0``.

    NaN where ``grad f0`` is zero, and where the sine of the angle between the
    heading and ``n0`` is below ``min_sine``.
    """

    def t(p):
        n = unit(f0_field.evaluate_gradient(p))
        g = unit(heading_fn(p))
        v = project(g, n)
        v[np.linalg.norm(v, axis=1) < min_sine] = np.nan
        return unit(v)

    return clipped(case, t)


def constant(vector):
    return lambda p: np.tile(vector, (len(p), 1))


def start_values(case, n=200, seed=5):
    s = case.start_points(n, seed)
    return np.c_[s, np.zeros(len(s))]


# ---------------------------------------------------------------- option comparison


@experiment
def methods():
    """Options a, b and c on all cases, with the exact t and with t from a fitted f0."""
    rows = []
    for cls in CASES:
        case = cls()
        fitted = fit_f0(case)
        directions = {
            "exact": case.t1,
            "from fitted f0": direction_from(case, fitted, case.t1),
        }
        for refine in (0.5, 1.0):
            cells = np.maximum((np.array(case.cells) * refine).astype(int), 2)
            for source, t in directions.items():

                def add(method, evaluate, seconds, dof, **extra):
                    row = {
                        "case": case.name,
                        "t": source,
                        "method": method,
                        "cells": "x".join(map(str, cells)),
                        "dof": int(dof),
                        **metrics(case, evaluate),
                        "seconds": seconds,
                        **extra,
                    }
                    rows.append(row)
                    show(row)

                step = 0.5 * float(np.min((case.hi - case.lo) / cells))
                p = case.samples(4000)
                started = time.perf_counter()
                trace(p, t, case.sigma, case.lo, case.hi, step)
                add(
                    "b: trace each point",
                    lambda q, t=t, step=step: trace(q, t, case.sigma, case.lo, case.hi, step)[0],
                    time.perf_counter() - started,
                    0,
                )
                field = solve_traced_grid(case.lo, case.hi, cells, t, case.sigma)
                add("b: trace grid nodes", field.evaluate_value, field.seconds, len(field.nodal))
                field = solve_upwind(case.lo, case.hi, cells, t, case.sigma)
                add("c: upwind", field.evaluate_value, field.seconds, len(field.nodal))
                values = start_values(case)
                for kind, rule in (
                    ("FDI", "centre"),
                    ("P1", "centroid"),
                    ("P1", "gauss4"),
                    ("P2", "centroid"),
                    ("P2", "gauss4"),
                ):
                    # P2 on half the cells has the same number of unknowns
                    c = np.maximum(cells // 2, 1) if kind == "P2" else cells
                    field = solve_least_squares(kind, case.lo, case.hi, c, t, values, rule)
                    add(f"a: {kind} {rule}", field.evaluate_value, field.seconds, field.dof)
    write("methods", rows)


@experiment
def weights():
    """Option a: weight of the distance rows, sample rule, and the kind of start data."""
    rows = []
    for cls in (Concentric, Similar, CurvedFault):
        case = cls()
        cells = np.maximum(np.array(case.cells) // 2, 2)
        centre = np.zeros((1, 4)) if cls is CurvedFault else start_values(case)[:1]
        if cls is Concentric:
            centre = np.array([[0.0, 1.0, 3.0, 0.0]])
        starts = {"200 points on the start": start_values(case), "1 point": centre}
        rng = np.random.default_rng(3)
        p = rng.uniform(case.lo, case.hi, (400, 3))
        p = p[case.reaches_start(p)][:12]
        starts["12 values in the volume"] = np.c_[p, case.distance(p)]
        for start, values in starts.items():
            for kind, rule in (
                ("FDI", "centre"),
                ("P1", "centroid"),
                ("P1", "gauss4"),
                ("P2", "centroid"),
                ("P2", "gauss4"),
            ):
                c = np.maximum(cells // 2, 1) if kind == "P2" else cells
                for w in (0.01, 0.1, 1.0, 10.0, 100.0):
                    field = solve_least_squares(kind, case.lo, case.hi, c, case.t1, values, rule, w)
                    row = {
                        "case": case.name,
                        "start": start,
                        "method": f"{kind} {rule}",
                        "w": w,
                        **metrics(case, field.evaluate_value),
                        "seconds": field.seconds,
                    }
                    rows.append(row)
                show(row)
    write("weights", rows)
