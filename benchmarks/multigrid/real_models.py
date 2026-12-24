"""Compare the preconditioners of the native FDI solver on models of real data.

Usage::

    python -m benchmarks.multigrid.real_models [--cases claudius map] [--nelements 100000]

Cases: ``claudius`` (seismic horizons, Carnarvon Basin), ``claudius_bounds`` (the same, but two
horizons are bounds, not values), ``map`` (Hamersley geological map) and ``map_faults`` (the same
map with its six faults). Columns:

* ``solves``, ``iters``: number of solves in the build, and their iterations.
* ``solve s``, ``build s``: median time of the solves and of the full build.
* ``shift m``: distance of the unit contacts from those of a tight solve (95 % and maximum),
  as ``|f - f_ref| / |grad f_ref|`` at the points that are near a contact.
* ``units``: part of the points with a different unit from the tight solve.
"""

# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, D103  (a measurement script)

import argparse
import logging
import statistics
from time import perf_counter

import numpy as np
from loop_interpolation import _native

from LoopStructural import GeologicalModel
from LoopStructural.datasets import load_claudius, load_geological_map_data
from LoopStructural.modelling import ProcessInputData

PRECONDITIONERS = ("jacobi", "multigrid")
REFERENCE_TOL = 1e-12


def _claudius(options, bounds=False):
    data, bb = load_claudius()
    if bounds:
        # 500 points of the two middle horizons: the value is only known to be in a range.
        data = data.reset_index(drop=True)
        data["l"], data["u"] = np.nan, np.nan
        drop = []
        for value, low, high in ((60, 40, 80), (250, 230, 270)):
            rows = data.index[data["val"] == value]
            keep = rows[:: len(rows) // 250]
            data.loc[keep, ["l", "u"]] = low, high
            data.loc[keep, "val"] = np.nan
            drop.extend(rows.difference(keep))
        data = data.drop(index=drop)
    model = GeologicalModel(bb[0], bb[1])
    model.data = data
    model.create_and_add_foliation("strati", interpolatortype="FDI", buffer=0.3, **options)
    return model, "strati", [0, 60, 250, 330]


def _map(options, faults=False):
    contacts, orientations, thickness, order, bbox, *fault_data = load_geological_map_data()
    locations, fault_orientations, properties, edges = fault_data
    group = "supergroup_0"
    extra = {}
    if faults:
        properties = properties.assign(interpolatortype="FDI")
        extra = {
            "fault_edges": edges,
            "fault_orientations": fault_orientations,
            "fault_locations": locations,
            "fault_properties": properties,
        }
    processor = ProcessInputData(
        contacts=contacts,
        contact_orientations=orientations.rename({"formation": "name"}, axis=1),
        thicknesses=dict(zip(thickness["name"], thickness["thickness"])),
        stratigraphic_order=[(group, list(order["unit name"]))],
        origin=bbox.loc["origin"].to_numpy(),
        maximum=bbox.loc["maximum"].to_numpy(),
        **extra,
    )
    processor.foliation_properties[group] = {
        "regularisation": 1.0,
        "interpolatortype": "FDI",
        **options,
    }
    model = GeologicalModel.from_processor(processor)
    for fault in model.faults:
        fault.builder.update_build_arguments(dict(options))
    values = model.data.loc[model.data["feature_name"] == group, "val"].dropna().unique()
    return model, group, sorted(values)


CASES = {
    "claudius": _claudius,
    "claudius_bounds": lambda o: _claudius(o, bounds=True),
    "map": _map,
    "map_faults": lambda o: _map(o, faults=True),
}


def build(case, preconditioner, nelements, tol):
    solves = []
    plain_solve = _native.solve

    def timed(interpolator, *args, **kwargs):
        start = perf_counter()
        converged = plain_solve(interpolator, *args, **kwargs)
        report = interpolator.latest_native_report
        solves.append((perf_counter() - start, report["iterations"], converged, report["warnings"]))
        return converged

    options = {
        "solver": "native",
        "nelements": nelements,
        "tol": tol,
        "solver_kwargs": {"preconditioner": preconditioner},
    }
    _native.solve = timed
    try:
        start = perf_counter()
        model, feature, contacts = CASES[case](options)
        model._native_build_enabled = False  # this build path has the report of each solve
        model.update()
        seconds = perf_counter() - start
    finally:
        _native.solve = plain_solve
    return model, feature, contacts, solves, seconds


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cases", nargs="+", default=list(CASES), choices=CASES)
    parser.add_argument("--nelements", type=int, nargs="+", default=[100_000])
    parser.add_argument("--tol", type=float, nargs="+", default=[1e-8])
    parser.add_argument("--repeat", type=int, default=3)
    args = parser.parse_args(argv)
    logging.disable(logging.WARNING)
    print(
        f"{'case':<16}{'cells':>8}{'tol':>7}{'preconditioner':>16}{'solves':>7}{'iters':>8}"
        f"{'solve s':>9}{'build s':>9}{'shift m':>19}{'units':>9}",
        flush=True,
    )
    for case in args.cases:
        for n in args.nelements:
            model, feature, contacts, *_ = build(case, "multigrid", n, REFERENCE_TOL)
            box = model.bounding_box
            axes = [np.linspace(a, b, 40) for a, b in zip(box.origin, box.maximum)]
            points = np.column_stack([a.ravel() for a in np.meshgrid(*axes, indexing="ij")])
            reference = model.evaluate_feature_value(feature, points)
            slope = np.linalg.norm(model.evaluate_feature_gradient(feature, points), axis=1)
            cell = np.linalg.norm([a[1] - a[0] for a in axes])
            gap = np.abs(reference[:, None] - np.asarray(contacts, float)).min(axis=1)
            near = gap < slope * cell
            for tol in args.tol:
                runs = {name: [] for name in PRECONDITIONERS}
                for _ in range(args.repeat):
                    for name in PRECONDITIONERS:
                        runs[name].append(build(case, name, n, tol))
                for name in PRECONDITIONERS:
                    model, _, _, solves, _ = runs[name][0]
                    value = model.evaluate_feature_value(feature, points)
                    shift = (np.abs(value - reference) / slope)[near]
                    unit = np.digitize(value, contacts) != np.digitize(reference, contacts)
                    solve_s = statistics.median(sum(s[0] for s in r[3]) for r in runs[name])
                    build_s = statistics.median(r[4] for r in runs[name])
                    shifts = f"{np.nanpercentile(shift, 95):.2g} / {np.nanmax(shift):.2g}"
                    print(
                        f"{case:<16}{n:>8}{tol:>7.0e}{name:>16}{len(solves):>7}"
                        f"{sum(s[1] for s in solves):>8}{solve_s:>9.2f}{build_s:>9.2f}"
                        f"{shifts:>19}{unit.mean():>9.2%}",
                        "" if all(s[2] for s in solves) else "NOT CONVERGED",
                        *{w for s in solves for w in s[3]},
                        flush=True,
                    )


if __name__ == "__main__":
    main()
