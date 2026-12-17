"""Experiments on the direction, the start surface, conflicts and the scale of T."""

from __future__ import annotations

import numpy as np

from .cases import Concentric, CurvedFault, Similar, project, unit
from .experiments import clipped, constant, experiment, fit_f0, show, start_values, write
from .methods import (
    STATUS,
    add_distance_rows,
    make_interpolator,
    metrics,
    solve_direct,
    solve_least_squares,
    solve_traced_grid,
    solve_upwind,
    trace,
)

Y_AXIS = np.array([0.0, 1.0, 0.0])


def angle(a, b):
    """Angle in degrees between two sets of vectors, 0 to 180."""
    return np.degrees(np.arccos(np.clip(np.einsum("ij,ij->i", unit(a), unit(b)), -1, 1)))


def cells_for(case, factor=0.5):
    return np.maximum((np.array(case.cells) * factor).astype(int), 2)


class FullRing(Concentric):
    """Concentric fold with the complete ring in the box, so the streamlines are loops."""

    name = "full ring"
    lo, hi = np.array([-6.0, 0.0, -6.0]), np.array([6.0, 2.0, 6.0])
    eval_lo, eval_hi = np.array([-5.5, 0.4, -5.5]), np.array([5.5, 1.6, 5.5])
    cells = (48, 4, 48)

    def start_points(self, n=200, seed=5):
        q = super().start_points(n, seed)
        q[:, 2] = np.abs(q[:, 2])
        return q


# ---------------------------------------------------------------- question 1


def pitch_direction(normal_fn, axis, pitch, sense=1.0):
    """``t`` from a reference axis and a pitch, in the layer.

    ``strike`` is the part of ``axis`` in the layer. The direction is
    ``sense cos(pitch) (strike x n0) + sin(pitch) strike``. It is not defined only
    where ``axis`` is parallel to ``n0``.
    """

    def t(p):
        n = normal_fn(p)
        strike = unit(project(np.tile(axis, (len(p), 1)), n))
        return sense * np.cos(pitch) * np.cross(strike, n) + np.sin(pitch) * strike

    return t


def fit_vector(case, points, vectors, cells):
    """Interpolate each component of a vector field with FDI."""
    parts = []
    for i in range(3):
        field = make_interpolator("FDI", case.lo, case.hi, cells)
        field.set_value_constraints(np.c_[points, vectors[:, i], np.ones(len(points))])
        field.setup_interpolator()
        solve_direct(field)
        parts.append(field)
    return lambda p: np.stack([f.evaluate_value(p) for f in parts], axis=1)


def fit_f1(case, data, normal_fn, cells, w=1.0):
    """The scalar field of today: values and the rows ``grad f1 . grad f0 = 0``."""
    field = make_interpolator("FDI", case.lo, case.hi, cells)
    field.set_value_constraints(np.c_[data, np.ones(len(data))])
    field.setup_interpolator()
    centres = field.support.barycentre
    field.add_gradient_orthogonal_constraints(centres, normal_fn(centres), w=w)
    solve_direct(field)
    return field


@experiment
def directions():
    """Question 1: the error of t, and the angle of t to the layers, for each way to make t."""
    rows = []
    setups = {
        "similar": (Similar(), 0.0, 1.0),
        "concentric": (Concentric(), 0.0, 1.0),
        "full ring": (FullRing(), 0.0, 1.0),
        "curved": (CurvedFault(), CurvedFault.alpha, -1.0),
    }
    for name, (case, pitch, sense) in setups.items():
        cells = cells_for(case)
        fitted = fit_f0(case, cells=case.cells)
        p = case.samples(4000)
        if name == "full ring":
            p = p[case.f0(p) > 0.3]
        truth = case.t1(p)
        for source, gradient in (("exact", case.grad_f0), ("fitted", fitted.evaluate_gradient)):

            def normal(q, gradient=gradient):
                return unit(gradient(q))

            for n_data in (6, 20):
                results = {}
                for seed in range(5):
                    rng = np.random.default_rng(100 + seed)
                    q = rng.uniform(case.lo, case.hi, (n_data, 3))
                    noise = np.tan(np.radians(5.0)) * rng.standard_normal((n_data, 3))
                    observed = unit(case.t1(q) + noise)
                    f1 = fit_f1(case, np.c_[q, case.distance(q)], normal, cells)
                    heading = fit_vector(case, q, observed, cells)
                    mean = unit(observed.mean(axis=0)[None])[0]
                    options = {
                        "grad f1 (now)": f1.evaluate_gradient,
                        "grad f1, projected": lambda x, f1=f1: project(
                            unit(f1.evaluate_gradient(x)), normal(x)
                        ),
                        "constant heading, projected": lambda x, mean=mean: project(
                            constant(mean)(x), normal(x)
                        ),
                        "fitted vector": heading,
                        "fitted vector, projected": lambda x, heading=heading: project(
                            unit(heading(x)), normal(x)
                        ),
                        "axis and pitch": pitch_direction(normal, Y_AXIS, pitch, sense),
                    }
                    for option, function in options.items():
                        v = function(p)
                        error = angle(v, truth)
                        leak = np.abs(90 - angle(v, case.grad_f0(p)))
                        own = np.abs(90 - angle(v, gradient(p)))
                        sine = np.linalg.norm(v, axis=1)
                        weak = np.mean(sine < 0.17) if "projected" in option else 0.0
                        results.setdefault(option, []).append(
                            [
                                np.nanmedian(error),
                                np.nanpercentile(error, 95),
                                np.nanpercentile(leak, 95),
                                np.nanmax(own),
                                np.nanmean(error > 90),
                                weak,
                            ]
                        )
                for option, values in results.items():
                    m = [float(v) for v in np.mean(values, axis=0)]
                    rows.append(
                        {
                            "case": name,
                            "f0": source,
                            "n_headings": n_data,
                            "option": option,
                            "error_median": m[0],
                            "error_p95": m[1],
                            "leak_p95": m[2],
                            "angle_to_own_f0_max": m[3],
                            "reversed": m[4],
                            "weak_heading": m[5],
                        }
                    )
                    show(rows[-1])
    write("directions", rows)


# ---------------------------------------------------------------- baseline


def build_now(case, kind, data, rule=None, step=10, nelements=3000, headings=None):
    """Coordinate 1 with ``StructuralFrameBuilder`` and the known ``f0``, as a model makes it."""
    import pandas as pd

    from LoopStructural.geometry import BoundingBox
    from LoopStructural.modelling.features import LambdaGeologicalFeature
    from LoopStructural.modelling.features.builders import StructuralFrameBuilder
    from LoopStructural.utils.helper import all_heading

    builder = StructuralFrameBuilder(
        interpolatortype=["FDI", kind, kind],
        bounding_box=BoundingBox(origin=case.lo, maximum=case.hi),
        nelements=nelements,
        name="frame",
        buffer=0.0,
    )
    c0 = LambdaGeologicalFeature(case.f0, name="c0", gradient_function=case.grad_f0)
    builder.builders[0]._feature = c0
    builder.frame.features[0] = c0
    frame = pd.DataFrame(np.nan, index=range(len(data)), columns=all_heading())
    frame[["X", "Y", "Z", "val"]] = data
    frame["feature_name"], frame["coord"], frame["w"] = "frame", 1, 1.0
    if headings is not None:
        frame[["nx", "ny", "nz"]] = headings
    builder.builders[1].add_data_from_data_frame(frame)
    builder.builders[2].add_data_from_data_frame(frame.iloc[:0])
    builder.build(w1=1.0, w3=0.0, orthogonal_sample_rule=rule, step=step)
    return builder.frame[1]


@experiment
def baseline():
    """The frame of today against option a, with the same values of T in the volume."""
    rows = []
    for cls in (Concentric, Similar, CurvedFault):
        case = cls()
        p = case.samples(2000, 7)
        for n_data in (4, 12, 40):
            results = {}

            def add(method, value, gradient, results=results, case=case, p=p):
                m = metrics(case, value)
                leak = np.abs(90 - angle(gradient(p), case.grad_f0(p)))
                results.setdefault(method, []).append(
                    [m["r"], m["nrmse"], m["rate_cv"], m["rate_bad"]]
                    + [np.nanmedian(leak), np.nanpercentile(leak, 95)]
                )

            for seed in range(5):
                q = np.random.default_rng(seed).uniform(case.eval_lo, case.eval_hi, (n_data, 3))
                data = np.c_[q, case.distance(q)]
                now = build_now(case, "FDI", data)
                add("now: FDI, step 10", now.evaluate_value, now.evaluate_gradient)
                now = build_now(case, "PLI", data, step=1)
                add("now: PLI, step 1", now.evaluate_value, now.evaluate_gradient)
                for kind, rule, c in (
                    ("FDI", "centre", cells_for(case)),
                    ("P1", "centroid", cells_for(case)),
                    ("P2", "gauss4", cells_for(case, 0.25)),
                ):
                    new = solve_least_squares(kind, case.lo, case.hi, c, case.t1, data, rule)
                    add(f"new: {kind} {rule}", new.evaluate_value, case.t1)
            for method, values in results.items():
                m = [float(v) for v in np.mean(values, axis=0)]
                rows.append(
                    {
                        "case": case.name,
                        "n_data": n_data,
                        "method": method,
                        "r": m[0],
                        "nrmse": m[1],
                        "rate_cv": m[2],
                        "rate_bad": m[3],
                        "leak_median": m[4],
                        "leak_p95": m[5],
                    }
                )
                show(rows[-1])
    write("baseline", rows)


@experiment
def same_data():
    """The frame of today against the new model with the same data for both.

    Each data point has the true T and a heading with 5 degrees of noise. The frame of
    today uses the headings as norm data, as the fault builder does. The new model
    does not use the true ``t``: it makes ``t`` from the same headings. All use the true f0.
    """
    rows = []
    for cls in (Concentric, Similar, CurvedFault):
        case = cls()
        sense = -1.0 if cls is CurvedFault else 1.0
        p = case.samples(2000, 7)
        box = (case.lo, case.hi, cells_for(case))
        for n_data in (4, 12, 40):
            results = {}
            for seed in range(5):
                rng = np.random.default_rng(seed)
                q = rng.uniform(case.eval_lo, case.eval_hi, (n_data, 3))
                data = np.c_[q, case.distance(q)]
                noise = np.tan(np.radians(5.0)) * rng.standard_normal((n_data, 3))
                observed = unit(case.t1(q) + noise)
                vector = fit_vector(case, q, observed, cells_for(case))
                across = np.einsum("ij,ij->i", observed, pitch_direction(case.n0, Y_AXIS, 0.0)(q))
                along = np.einsum(
                    "ij,ij->i", observed, pitch_direction(case.n0, Y_AXIS, np.pi / 2)(q)
                )
                pitch = np.arctan2(np.mean(along), np.mean(sense * across))
                directions_ = {
                    "fitted vector": lambda x, vector=vector, case=case: unit(
                        project(unit(vector(x)), case.n0(x))
                    ),
                    "axis and pitch": pitch_direction(case.n0, Y_AXIS, pitch, sense),
                }
                now = build_now(case, "FDI", data)
                options = {"now: values": (now.evaluate_value, now.evaluate_gradient)}
                now = build_now(case, "FDI", data, headings=observed)
                options["now: values and headings"] = (now.evaluate_value, now.evaluate_gradient)
                for name, t in directions_.items():
                    new = solve_least_squares("FDI", *box, t, data)
                    options[f"new: {name}"] = (new.evaluate_value, t)
                for name, (value, t) in options.items():
                    m = metrics(case, value)
                    error = angle(t(p), case.t1(p))
                    results.setdefault(name, []).append(
                        [m["r"], m["nrmse"], m["rate_cv"], m["rate_bad"]]
                        + [np.nanmedian(error), np.nanpercentile(error, 95)]
                    )
            for name, values in results.items():
                names = ("r", "nrmse", "rate_cv", "rate_bad", "t_error_median", "t_error_p95")
                m = [float(v) for v in np.mean(values, axis=0)]
                rows.append(
                    {"case": case.name, "n_data": n_data, "method": name} | dict(zip(names, m))
                )
                show(rows[-1])
    write("same_data", rows)


# ---------------------------------------------------------------- question 3


@experiment
def starts():
    """Question 3: how the choice of the start surface changes T, and what is not reached."""
    rows = []
    for cls, centre in (
        (CurvedFault, (0.0, 0.0, 0.0)),
        (Similar, (6.0, 1.0, None)),
        (Similar, (8.75, 1.0, None)),
        (Concentric, (2.5, 1.0, 2.5)),
    ):
        case = cls()
        c = np.array([[v if v is not None else 0.0 for v in centre]])
        if cls is Similar:
            c[0, 2] = case.fold.profile(c[0, 0])
        tc = case.t1(c)[0]

        def plane(q, c=c, tc=tc):
            return (q - c) @ tc

        rng = np.random.default_rng(2)
        q = rng.uniform(case.lo, case.hi, (4000, 3))
        on_plane = q - plane(q)[:, None] * tc
        on_plane = on_plane[case.inside(on_plane)][:200]
        cells = cells_for(case)
        step = 0.5 * float(np.min((case.hi - case.lo) / cells))
        p = case.samples(4000)
        if cls is Concentric:
            angle_c = np.arctan2(c[0, 0], c[0, 2])
            truth = case.f0(p) * (np.arctan2(p[:, 0], p[:, 2]) - angle_c)
        else:
            truth = case.distance(p) - case.distance(c)[0]

        def add(start, method, value, status=None, case=case, c=c, truth=truth):
            ok = np.isfinite(value)
            error = value[ok] - truth[ok]
            row = {
                "case": case.name,
                "centre": f"{c[0, 0]:g} {c[0, 1]:g} {c[0, 2]:.3g}",
                "start": start,
                "method": method,
                "no_T": float(np.mean(~ok)),
                "r": float(np.corrcoef(value[ok], truth[ok])[0, 1]),
                "offset_rms": float(np.sqrt(np.mean(error**2))),
                "offset_max": float(np.abs(error).max()),
                "T_range": float(np.ptp(truth)),
            }
            if status is not None:
                row.update({v: float(np.mean(status == k)) for k, v in STATUS.items()})
            rows.append(row)
            show(row)

        normal_plane = "plane normal to t at the centre"
        d, status, _ = trace(p, case.t1, plane, case.lo, case.hi, step)
        add(normal_plane, "b: trace", d, status)
        if cls is CurvedFault:
            d, status, _ = trace(p, case.t1, case.sigma, case.lo, case.hi, step)
            add("n0 lines through the t2 line", "b: trace", d, status)
        field = solve_upwind(case.lo, case.hi, cells, case.t1, plane)
        add(normal_plane, "c: upwind", field.evaluate_value(p))
        for kind, rule in (("FDI", "centre"), ("P1", "centroid")):
            solve = (kind, case.lo, case.hi, cells, case.t1)
            field = solve_least_squares(*solve, np.c_[on_plane, np.zeros(len(on_plane))], rule)
            add(normal_plane, f"a: {kind}", field.evaluate_value(p))
            field = solve_least_squares(*solve, np.c_[c, 0.0], rule)
            add("1 point, T = 0", f"a: {kind}", field.evaluate_value(p))
            # as the fault builder does now: value and gradient at the centre
            field = make_interpolator(kind, case.lo, case.hi, cells)
            field.set_value_constraints(np.c_[c, 0.0, 1.0])
            field.set_normal_constraints(np.c_[c, tc[None], 1.0])
            field.setup_interpolator()
            add_distance_rows(field, case.t1, rule)
            solve_direct(field)
            add("1 point, T = 0 and grad T = t", f"a: {kind}", field.evaluate_value(p))
    write("starts", rows)


@experiment
def loops():
    """Question 3: streamlines that are loops, and a start surface that ends inside the box."""
    case = FullRing()
    rows = []
    cells = np.array([48, 4, 48])

    def half(p):
        return np.where(case.f0(p) < 3.0, p[:, 0], 1.0)

    p = case.samples(6000)
    r, t, truth = case.f0(p), case.t1(p), case.distance(p)
    theta = np.degrees(np.abs(np.arctan2(p[:, 0], p[:, 2])))
    full_points = case.start_points(200)
    half_points = full_points[full_points[:, 2] < 3.0]
    for start, sigma, points in (
        ("theta = 0, all r", case.sigma, full_points),
        ("theta = 0, r < 3", half, half_points),
    ):
        reach = r < (3.0 if "r < 3" in start else 6.0)

        def add(method, field, reach=reach, start=start):
            value = field.evaluate_value(p)
            rate = np.einsum("ij,ij->i", field.evaluate_gradient(p), t)
            ok = np.isfinite(value)
            flagged = ~ok | ~(np.abs(rate - 1) < 0.2)
            wrong = ok & (np.abs(value - truth) > 0.1 * np.abs(truth).max())
            rows.append(
                {
                    "start": start,
                    "method": method,
                    "no_T_where_reached": float(np.mean(~ok[reach])),
                    "T_where_not_reached": float(np.mean(ok[~reach])),
                    "wrong_where_reached": float(np.mean(wrong[reach])),
                    "wrong_within_60_deg_of_cut": float(np.mean(wrong[reach & (theta > 120)])),
                    "wrong_elsewhere": float(np.mean(wrong[reach & (theta <= 120)])),
                    "wrong_and_flagged": float(np.mean(flagged[wrong])) if wrong.any() else 1.0,
                    "right_and_flagged": float(np.mean(flagged[ok & ~wrong])),
                }
            )
            show(rows[-1])

        args = (case.lo, case.hi, cells, case.t1)
        add("b: trace grid nodes", solve_traced_grid(*args, sigma, max_length=50.0))
        add("c: upwind", solve_upwind(*args, sigma))
        values = np.c_[points, np.zeros(len(points))]
        for kind in ("FDI", "P1"):
            add(f"a: {kind}", solve_least_squares(kind, *args, values))

        def cut(q, reach=reach, start=start):
            """No rows in a wedge at the cut, and none on loops that do not reach the start."""
            v = case.t1(q)
            far = np.abs(np.arctan2(q[:, 0], q[:, 2])) > np.radians(150)
            v[far | (case.f0(q) > (3.0 if "r < 3" in start else 6.0))] = np.nan
            return v

        add(
            "a: FDI, no rows at the cut",
            solve_least_squares("FDI", case.lo, case.hi, cells, cut, values),
        )
        _, status, _ = trace(p, case.t1, sigma, case.lo, case.hi, 0.1, 50.0)
        print({v: float(np.mean(status == k)) for k, v in STATUS.items()}, flush=True)
    write("loops", rows)


# ---------------------------------------------------------------- question 4


@experiment
def conflicts():
    """Question 4: one wrong value of T among 12. Which indicator finds it?

    Two truths: ``T = s(x)`` (the start is a plane x = constant), and ``T = s(x) + 0.5 c0``
    (the same t and rate, but a start surface that nobody knows).
    """
    case = Similar()
    cells = cells_for(case)
    rows = []

    def reference(p):
        return p[:, 0] - 6.0

    for start, slope in (("plane x = constant", 0.0), ("oblique, not known", 0.5)):
        for error in (0.5, 1.0, 2.0):
            hits, size = {}, {}
            for seed in range(20):
                rng = np.random.default_rng(seed)
                q = np.c_[rng.uniform(1, 11, 12), rng.uniform(0.2, 1.8, 12)]
                q = np.c_[q, rng.uniform(-1.2, 1.2, 12)]
                f0 = case.f0(q)
                observed = case.distance(q) + slope * f0
                bad = seed % 12
                observed[bad] += error * (1 if seed % 2 else -1)
                data = np.c_[q, observed]

                def solve(keep, data=data):
                    return solve_least_squares("FDI", case.lo, case.hi, cells, case.t1, data[keep])

                fit = solve(np.ones(12, bool))
                rate = np.einsum("ij,ij->i", fit.evaluate_gradient(q), case.t1(q))
                left = []
                for i in range(12):
                    value = solve(np.arange(12) != i).evaluate_value(q[i : i + 1])[0]
                    left.append(abs(value - observed[i]))
                tau = trace(q, case.t1, reference, case.lo - 5, case.hi + 5, 0.1)[0]
                offset = observed - tau
                # the offset is a function of the streamline: a robust line in f0
                i, j = np.triu_indices(12, 1)
                b = np.median((offset[i] - offset[j]) / (f0[i] - f0[j]))
                rest = offset - b * f0
                indicators = {
                    "residual of the value": np.abs(fit.evaluate_value(q) - observed),
                    "rate at the value": np.abs(rate - 1),
                    "leave one out": np.array(left),
                    "path length, constant offset": np.abs(offset - np.median(offset)),
                    "path length, offset linear in f0": np.abs(rest - np.median(rest)),
                }
                for name, value in indicators.items():
                    hits.setdefault(name, []).append(np.argmax(value) == bad)
                    size.setdefault(name, []).append((value[bad], np.delete(value, bad).max()))
            for name, hit in hits.items():
                s = np.mean(size[name], axis=0)
                rows.append(
                    {
                        "start": start,
                        "error": error,
                        "indicator": name,
                        "found_first": float(np.mean(hit)),
                        "wrong_value": float(s[0]),
                        "largest_good_value": float(s[1]),
                    }
                )
                show(rows[-1])
    write("conflicts", rows)


@experiment
def scale():
    """The constant of proportion is not known: solve for it together with T."""
    rows = []
    for cls in (Concentric, Similar, CurvedFault):
        case = cls()
        for true_rate, noise in ((3.7, 0.0), (3.7, 0.05), (0.05, 0.0)):
            for n_data in (4, 12):
                estimates = []
                for seed in range(5):
                    rng = np.random.default_rng(seed)
                    q = rng.uniform(case.eval_lo, case.eval_hi, (n_data, 3))
                    v = case.distance(q)
                    v = true_rate * (v + noise * np.ptp(v) * rng.standard_normal(n_data))
                    # the solution is linear in the rate, so two solves are sufficient
                    parts = []
                    for values, rate in ((v, 0.0), (0 * v, 1.0)):
                        f = solve_least_squares(
                            "FDI", case.lo, case.hi, cells_for(case), case.t1,
                            np.c_[q, values], rate=rate,
                        )  # fmt: skip
                        a, b = f.build_matrix()
                        parts.append(a @ f.c - b)
                    estimates.append(-(parts[0] @ parts[1]) / (parts[1] @ parts[1]) / true_rate)
                rows.append(
                    {
                        "case": case.name,
                        "rate": true_rate,
                        "noise": noise,
                        "n_data": n_data,
                        "estimate/true mean": float(np.mean(estimates)),
                        "min": float(np.min(estimates)),
                        "max": float(np.max(estimates)),
                    }
                )
                show(rows[-1])
    write("scale", rows)


@experiment
def core():
    """Question 1: the zone near the fold core, where grad(f0) goes to zero.

    Full ring, ``t`` from the fold axis and a fitted f0. The rows of option a are
    removed in a wedge at the cut, and with the gate also where ``|grad f0| < 0.5``.
    T is compared outside 60 degrees of the cut.
    """
    case = FullRing()
    f0_field = fit_f0(case)
    h = 0.25
    gradient = clipped(case, f0_field.evaluate_gradient)
    make_t = pitch_direction(lambda q: unit(gradient(q)), Y_AXIS, 0.0)

    def cut(q, gate):
        v = make_t(q)
        v[np.abs(np.arctan2(q[:, 0], q[:, 2])) > np.radians(150)] = np.nan
        v[np.linalg.norm(gradient(q), axis=1) < gate] = np.nan
        return v

    box = (case.lo, case.hi, np.array(case.cells))
    fields = {
        "a": solve_least_squares("FDI", *box, lambda q: cut(q, 0.0), start_values(case)),
        "a, gate": solve_least_squares("FDI", *box, lambda q: cut(q, 0.5), start_values(case)),
        "c": solve_upwind(*box, lambda q: make_t(q), case.sigma),
    }
    rng = np.random.default_rng(1)
    rows = []
    for low, high in ((0, 1), (1, 2), (2, 4), (4, 8), (8, 22)):
        n = 2000
        r = h * np.sqrt(rng.uniform(low**2, high**2, n))
        angle_ = rng.uniform(-np.pi, np.pi, n)
        p = np.c_[r * np.sin(angle_), rng.uniform(0.4, 1.6, n), r * np.cos(angle_)]
        away = np.abs(angle_) <= np.radians(120)
        size = np.linalg.norm(gradient(p), axis=1)
        error = angle(make_t(p), case.t1(p))
        row = {
            "r/cell": f"{low}-{high}",
            "grad_f0_median": float(np.median(size)),
            "grad_f0_below_0.5": float(np.mean(size < 0.5)),
            "t_error_median": float(np.nanmedian(error)),
            "t_error_p95": float(np.nanpercentile(error, 95)),
        }
        for name, field in fields.items():
            difference = np.abs(field.evaluate_value(p) - case.distance(p))[away]
            row[f"{name}: T_error_p95"] = float(np.nanpercentile(difference, 95))
            row[f"{name}: no_T"] = float(np.mean(~np.isfinite(difference)))
        rows.append(row)
        show(row)
    write("core", rows)
