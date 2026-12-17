"""Experiments on coordinate 0, continuity, cost and fault displacement."""

from __future__ import annotations

import time

import numpy as np

from .cases import Case, Concentric, CurvedFault, Planar, Similar, project, unit
from .experiments import direction_from, experiment, fit_f0, show, start_values, write
from .experiments_frames import Y_AXIS, angle, cells_for, pitch_direction
from .methods import (
    add_distance_rows,
    make_interpolator,
    metrics,
    solve_least_squares,
    solve_traced_grid,
    solve_upwind,
    trace,
)

# ---------------------------------------------------------------- question 6


class UnevenLayers(Concentric):
    """Concentric fold whose ``f0`` is a stratigraphic value: ``f0 = 10 log(1 + r / 4)``."""

    name = "concentric, uneven layers"

    def f0(self, p):
        return 10 * np.log1p(super().f0(p) / 4)

    def grad_f0(self, p):
        return super().grad_f0(p) * (10 / (4 + Concentric.f0(self, p)))[:, None]

    reaches_start = Case.inside


@experiment
def coordinate0():
    """Question 6: f0 as a distance, and a separate T0 with ``n0 . grad(T0) = 1``."""
    rows = []
    for case, level in (
        (Concentric(), 3.0),
        (UnevenLayers(), 10 * np.log1p(3.0 / 4)),
        (Similar(), 0.0),
        (CurvedFault(), 0.0),
    ):
        cells = case.cells
        fitted = fit_f0(case, cells=cells)
        p = case.samples(3000)
        p = p[(p[:, 0] ** 2 + p[:, 2] ** 2) > 0.25] if isinstance(case, Concentric) else p
        # the true distance along the lines of n0, in a box that does not cut them
        true, _, _ = trace(
            p,
            lambda q, case=case: unit(case.grad_f0(q)),
            lambda q, case=case, level=level: case.f0(q) - level,
            case.lo - 10.0,
            case.hi + 10.0,
            0.05,
        )
        ok = np.isfinite(true)
        p, true = p[ok], true[ok]
        n = case.n0(p)
        # points on the level of the fitted field, with Newton steps
        q = np.random.default_rng(4).uniform(case.lo, case.hi, (4000, 3))
        for _ in range(8):
            x = np.clip(q, case.lo + 1e-6, case.hi - 1e-6)
            g, v = fitted.evaluate_gradient(x), fitted.evaluate_value(x)
            q = q - ((v - level) / np.maximum((g**2).sum(1), 1e-3))[:, None] * g
        q = q[case.inside(q)]
        q = q[np.abs(fitted.evaluate_value(q) - level) < 1e-3][:300]

        def normal(x, fitted=fitted):
            return unit(fitted.evaluate_gradient(x))

        t0 = solve_least_squares("FDI", case.lo, case.hi, cells, normal, np.c_[q, np.zeros(len(q))])
        h = 0.02
        for name, field, shift in (("f0 itself", fitted, level), ("separate T0", t0, 0.0)):
            v = field.evaluate_value(p) - shift
            k = float(v @ true / (v @ v))
            rate = (field.evaluate_value(p + h * n) - field.evaluate_value(p - h * n)) / (2 * h)
            tilt = angle(field.evaluate_gradient(p), n)
            rows.append(
                {
                    "case": case.name,
                    "field": name,
                    "r": float(np.corrcoef(v, true)[0, 1]),
                    "nrmse": float(np.sqrt(np.mean((k * v - true) ** 2)) / true.std()),
                    "rate_cv": float(rate.std() / rate.mean()),
                    "rate_p1/median": float(np.percentile(rate, 1) / np.median(rate)),
                    "rate_p99/median": float(np.percentile(rate, 99) / np.median(rate)),
                    "angle_to_n0_median": float(np.median(tilt)),
                    "angle_to_n0_p95": float(np.percentile(tilt, 95)),
                }
            )
            show(rows[-1])
    fold = Similar().fold
    x = np.linspace(0, 12, 4001)
    radius = (1 + fold.slope(x) ** 2) ** 1.5 / np.abs(fold.curvature(x))
    print("smallest radius of curvature of the similar fold", radius.min(), flush=True)
    write("coordinate0", rows)


# ---------------------------------------------------------------- continuity and cost


@experiment
def jumps():
    """Steps of T between points that are 1e-3 apart, with t from a fitted f0."""
    rows = []
    for cls in (Concentric, Similar, CurvedFault):
        case = cls()
        cells = cells_for(case)
        fitted = fit_f0(case, cells=cells)
        t = direction_from(case, fitted, case.t1)
        p = case.samples(20000)
        delta = 1e-3 * unit(np.random.default_rng(0).standard_normal(p.shape))
        size = float(np.min((case.hi - case.lo) / cells))

        def add(method, function, case=case, p=p, delta=delta, size=size):
            a, b = function(p), function(p + delta)
            jump = np.abs(a - b)[np.isfinite(a) & np.isfinite(b)]
            rows.append(
                {
                    "case": case.name,
                    "method": method,
                    "cell": size,
                    "ratio_p99": float(np.percentile(jump, 99) / 1e-3),
                    "ratio_p99.9": float(np.percentile(jump, 99.9) / 1e-3),
                    "max_jump": float(jump.max()),
                }
            )
            show(rows[-1])

        def run(step, euler, case=case, t=t):
            return lambda q: trace(q, t, case.sigma, case.lo, case.hi, step, euler=euler)[0]

        add("b: Euler, 1/2 cell", run(size / 2, True))
        add("b: RK4, 1/2 cell", run(size / 2, False))
        add("b: RK4, 1/8 cell", run(size / 8, False))
        args = (case.lo, case.hi, cells, t)
        add("b: trace grid nodes", solve_traced_grid(*args, case.sigma).evaluate_value)
        add("c: upwind", solve_upwind(*args, case.sigma).evaluate_value)
        add("a: FDI", solve_least_squares("FDI", *args, start_values(case)).evaluate_value)
    write("jumps", rows)


@experiment
def cost():
    """Time against the number of nodes, with the cg solver of the library for option a."""
    rows = []
    case = CurvedFault()
    fitted = fit_f0(case, cells=(20, 20, 20))
    t = direction_from(case, fitted, case.t1)
    values = start_values(case)
    for n in (16, 32, 56):
        cells = np.full(3, n)

        def add(method, field, seconds, dof, note="", n=n):
            m = metrics(case, field.evaluate_value, n=2000)
            rows.append(
                {
                    "cells": n**3,
                    "dof": int(dof),
                    "method": method,
                    "seconds": seconds,
                    "nrmse": m["nrmse"],
                    "rate_cv": m["rate_cv"],
                    "note": note,
                }
            )
            show(rows[-1])

        field = solve_traced_grid(case.lo, case.hi, cells, t, case.sigma)
        add("b: trace grid nodes", field, field.seconds, len(field.nodal))
        field = solve_upwind(case.lo, case.hi, cells, t, case.sigma)
        add("c: upwind", field, field.seconds, len(field.nodal), f"{field.sweeps} sweeps")
        for kind, rule in (
            ("FDI", "centre"),
            ("P1", "centroid"),
            ("P1", "gauss4"),
            ("P2", "gauss4"),
        ):
            started = time.perf_counter()
            field = make_interpolator(kind, case.lo, case.hi, cells // 2 if kind == "P2" else cells)
            field.set_value_constraints(np.c_[values, np.ones(len(values))])
            field.setup_interpolator()
            add_distance_rows(field, t, rule)
            setup = time.perf_counter() - started
            field.solve_system("cg", solver_kwargs={"rtol": 1e-6, "maxiter": 20000})
            seconds = time.perf_counter() - started
            add(f"a: {kind} {rule}", field, seconds, field.dof, f"setup {setup:.2f} s")
    write("cost", rows)


# ---------------------------------------------------------------- faults


class FrameMember:
    """Fault frame coordinate with a value and a direction that is not its gradient."""

    def __init__(self, value_fn, direction_fn, name):
        self.value_fn, self.direction_fn, self.name = value_fn, direction_fn, name

    def evaluate_value(self, points, ignore_regions=False):
        return self.value_fn(np.asarray(points, dtype=float))

    def evaluate_gradient(self, points, ignore_regions=False):
        return self.direction_fn(np.asarray(points, dtype=float))


def segment(values, direction, displacement, steps):
    """``FaultSegment`` of the library with the direction and distance members."""
    from LoopStructural.modelling.features.fault import FaultSegment

    members = [FrameMember(v, direction, f"c{i}") for i, v in enumerate(values)]
    return FaultSegment("fault", members, steps=steps, displacement=displacement)


def build_fault_now(case, slip, displacement, steps, nelements, spacing=4.0):
    """The fault of the library, from points on the fault, a centre, a normal and a slip."""
    import pandas as pd

    from LoopStructural import GeologicalModel

    offsets = np.arange(-8.0, 8.1, spacing)
    if isinstance(case, CurvedFault):
        a, y = np.meshgrid(offsets / case.R, offsets, indexing="ij")
        a, y = a.ravel(), y.ravel()
        points = np.c_[case.R * np.cos(a) - case.R, y, case.R * np.sin(a)]
    else:
        y, z = np.meshgrid(offsets, offsets, indexing="ij")
        points = np.c_[np.zeros(y.size), y.ravel(), z.ravel()]
    n = len(points)
    data = pd.DataFrame(points, columns=["X", "Y", "Z"]).assign(
        val=np.zeros(n), coord=np.zeros(n), feature_name="fault", w=np.ones(n)
    )
    model = GeologicalModel(case.lo, case.hi)
    model.data = data
    fault = model.create_and_add_fault(
        "fault",
        displacement,
        data=data,
        interpolatortype="FDI",
        fault_center=np.zeros(3),
        fault_normal_vector=np.array([1.0, 0.0, 0.0]),
        fault_slip_vector=slip,
        major_axis=20,
        minor_axis=10,
        intermediate_axis=20,
        fault_buffer=0.2,
        nelements=nelements,
        fault_trace_anisotropy=0,
        fault_dip_anisotropy=0,
    )
    fault.steps = steps
    fault.builder.build(
        solver="cg",
        solver_kwargs={"rtol": 1e-10, "atol": 1e-12, "maxiter": 20000},
        w1=1,
        w2=1,
        w3=1,
        step=10,
    )
    return fault


@experiment
def faults():
    """Displacement of points against the analytic displacement, for both fault profiles."""
    rows = []
    displacement, steps = 3.0, 20
    grid = np.arange(-8.0, 8.1, 1.0)
    for case in (Planar(), CurvedFault()):
        curved = isinstance(case, CurvedFault)
        slip = case.t1(np.zeros((1, 3)))[0]
        p = np.stack(np.meshgrid(grid, grid, grid, indexing="ij"), axis=-1).reshape(-1, 3)
        p = p[np.abs(case.f0(p)) >= 0.5]
        exact = [lambda q, f=f: f(q) / 20.0 for f in (case.f0, case.distance, case.distance2)]
        now = build_fault_now(case, slip, displacement, steps, 10_000)
        now.apply_to_points(p[:5])
        f0, f1 = now[0], now[1]

        def normal(q, f0=f0):
            return unit(f0.evaluate_gradient(q))

        def projected(heading, normal=normal):
            return lambda q: unit(project(unit(heading(q)), normal(q)))

        options = {
            "grad gy": projected(f1.evaluate_gradient),
            "constant slip": projected(lambda q, slip=slip: np.tile(slip, (len(q), 1))),
            "strike and pitch": pitch_direction(
                normal, Y_AXIS, case.alpha if curved else 0.0, -1.0 if curved else 1.0
            ),
        }
        segments = {"exact frame, 20 steps": segment(exact, case.t1, displacement, steps)}
        segments["now"] = now
        rng = np.random.default_rng(1)
        plane = rng.uniform(case.lo, case.hi, (300, 3))
        for heading, t1 in options.items():
            assert np.median(np.einsum("ij,ij->i", t1(p), case.t1(p))) > 0, heading

            def t2(q, t1=t1, normal=normal):
                return np.cross(normal(q), t1(q))

            fields = []
            for t, centre_normal in ((t1, slip), (t2, np.cross([1.0, 0.0, 0.0], slip))):
                s = plane - (plane @ centre_normal)[:, None] * centre_normal
                s = s[case.inside(s)]
                fields.append(
                    solve_least_squares(
                        "FDI", case.lo - 2, case.hi + 2, (16, 16, 16), t, np.c_[s, 0 * s[:, 0]]
                    )
                )
            values = [f0.evaluate_value] + [
                lambda q, f=f: f.evaluate_value(q) / 20.0 for f in fields
            ]
            segments[f"new: {heading}"] = segment(values, t1, displacement, steps)
            # the same T1, T2 method with the true f0: the error that is not from f0
            if heading == "strike and pitch":
                fields = []
                for t, centre_normal in (
                    (case.t1, slip),
                    (
                        lambda q, case=case: np.cross(case.n0(q), case.t1(q)),
                        np.cross([1.0, 0.0, 0.0], slip),
                    ),
                ):
                    s = plane - (plane @ centre_normal)[:, None] * centre_normal
                    s = s[case.inside(s)]
                    fields.append(
                        solve_least_squares(
                            "FDI", case.lo - 2, case.hi + 2, (16, 16, 16), t,
                            np.c_[s, 0 * s[:, 0]],
                        )  # fmt: skip
                    )
                values = [exact[0]] + [lambda q, f=f: f.evaluate_value(q) / 20.0 for f in fields]
                segments["new: strike and pitch, true f0"] = segment(
                    values, case.t1, displacement, steps
                )
        for profile in ("BaseFault", "BaseFault3D"):
            reference = segment(exact, case.t1, displacement, 640)
            reference.faultfunction = profile
            truth = reference.apply_to_points(p)
            for method, fault in segments.items():
                fault.faultfunction = profile
                started = time.perf_counter()
                new = fault.apply_to_points(p)
                seconds = time.perf_counter() - started
                error = np.linalg.norm(new - truth, axis=1)
                across = np.abs(case.f0(new) - case.f0(p))
                member = fault.features[0]
                own = np.abs(member.evaluate_value(new) - member.evaluate_value(p)) * 20.0
                rows.append(
                    {
                        "case": case.name,
                        "profile": profile,
                        "method": method,
                        "error_rms": float(np.sqrt(np.mean(error**2))),
                        "error_p95": float(np.percentile(error, 95)),
                        "error_max": float(error.max()),
                        "across_f0_rms": float(np.sqrt(np.mean(across**2))),
                        "across_f0_max": float(across.max()),
                        "across_own_f0_rms": float(np.sqrt(np.nanmean(own**2))),
                        "across_own_f0_max": float(np.nanmax(own)),
                        "true_move_max": float(np.linalg.norm(truth - p, axis=1).max()),
                        "seconds": seconds,
                    }
                )
                show(rows[-1])
        # is the coordinate 0 of the builder a distance?
        rate = np.linalg.norm(f0.evaluate_gradient(p), axis=1)
        print(case.name, "cv of |grad f0| of the builder", rate.std() / rate.mean(), flush=True)
    write("faults", rows)
