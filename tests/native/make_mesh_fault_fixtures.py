"""Write the Python instruction references of the mesh fault cases for the Rust tests.

For each case of ``MESH_CASES`` and each method of ``METHODS`` (``PLI`` and ``P2``)
this script loads the version 2 recipe of the case, sets ``interpolatortype`` of each
fault to the method and builds the faults with the Python path (no native build). It
writes ``<case>__<fault>__<method>.json`` in
``packages/loop_model_core/tests/data/mesh_faults``. For ``an_fault_throw`` it also
writes ``an_fault_throw__fault__<method>_gauss4.json`` for each method. The recipe of
these files has ``orthogonal_sample_rule: gauss4``.

Before the build, the script wraps ``add_gradient_orthogonal_constraints`` of the P1 and
P2 interpolator classes at run time. The wrapper records ``name``, ``points``, ``vectors``
and ``w`` of each call. The points are local. The source of the interpolators does not
change.

The keys of a file are:

- ``feature``, ``method`` and ``geometry`` (as the fault files of spec 019).
- ``support``: ``origin``, ``step``, ``cells``, ``n_nodes``, ``n_elements`` and ``nodes``
  (the nodes 0, n/2 and n-1). All values are local.
- ``barycentres``: the barycentres of the first 10 elements.
- ``jobs``: the 3 jobs. Each job has ``coordinate``, the tables ``value``, ``gradient``,
  ``normal`` and ``tangent`` (``cols`` and the row-major ``values``, local frame, from the
  getters of the interpolator) and ``orthogonal``. The ``orthogonal`` list has the keys
  ``reference`` (``fault`` and ``coordinate``), ``points`` and ``weight`` (the weight as
  the interpolator gets it).
- ``order``: the mesh order, 1 for PLI and 2 for P2.
- ``sample_rule``: ``orthogonal_sample_rule`` of the fault, or null.

The script writes nothing for a file that exists, unless you give ``--force``. If Python
fails for a case, it writes ``<case>__<method>.failed.json`` with the error and goes on.

With ``--npz`` the script writes the solved references. It builds each case and method
once (no ``gauss4`` build) and writes ``<case>__<method>.npz`` in the same folder. It also
writes the JSON file of a fault when that file is missing. The keys of an ``.npz`` file are:

- ``points::<fault>``: the centres of the cells of a (20, 20, 10) grid in the world box of
  the Python support of the fault, x slowest. For P2 this box is the model box with the
  buffer.
- ``frame::<fault>::<c>`` for c in 0, 1, 2: ``model[fault][c].evaluate_value`` at these
  points.
- ``model_points``: the centres of the cells of a (20, 20, 10) grid in the model box.
- ``displacement::<fault>``: ``model[fault].evaluate_displacement(model_points)``.
- ``ids``: ``model.evaluate_model(model_points)``, only for the cases of ``IDS_CASES``.
- ``iterations::<fault>::<c>`` for c in 0, 1, 2: the CG iterations of the solve of the
  coordinate, and ``nodes::<fault>``: the unknowns of the solve. The script raises an error
  if a solve does not converge or needs more than ``10 * nodes`` iterations.

If Python fails, the script writes ``<case>__<method>.failed.json`` and goes on. It does
not write an ``.npz`` file that exists, unless you give ``--force``.

Run it from the repository root:
``python tests/native/make_mesh_fault_fixtures.py [--force] [--npz]``
"""

from __future__ import annotations

import argparse
import contextlib
import importlib.util
import json
import pathlib
import sys
from collections.abc import Iterator

import numpy as np

from LoopStructural.modelling.core._recipe_io import read_recipe_file
from LoopStructural.modelling.core._recipe_loader import model_from_recipe
from LoopStructural.modelling.core.geological_model import GeologicalModel

_SCRIPT = pathlib.Path(__file__).resolve().parent / "make_instruction_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_instruction_fixtures", _SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
sys.modules.setdefault("make_instruction_fixtures", fixtures)
_spec.loader.exec_module(fixtures)

ROOT = fixtures.ROOT
CASE_FOLDER = fixtures.CASE_FOLDER
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "mesh_faults"
#: Name of the case folder that has a mesh fault reference.
MESH_CASES = [
    "an_fault_throw",
    "an_fault_tip",
    "ex_fault_1_fault_only",
    "ex_basic_7_fault_parameters_a",
]
#: The methods of the faults.
METHODS = ("PLI", "P2")
#: The case that also has the sample rule ``gauss4``.
GAUSS_CASE = "an_fault_throw"
#: Mesh order of each method.
ORDER = {"PLI": 1, "P2": 2}
#: The cases that also have the ``ids`` of the model in the ``.npz`` file.
IDS_CASES = ("an_fault_throw", "an_fault_tip", "ex_basic_7_fault_parameters_a")
#: The cell count of the grids of the points of an ``.npz`` file.
GRID = (20, 20, 10)


@contextlib.contextmanager
def _record_orthogonal() -> Iterator[list]:
    """Wrap ``add_gradient_orthogonal_constraints`` of the P1 and P2 interpolators.

    The wrapper keeps a copy of ``name``, ``points``, ``vectors`` and ``w`` of each call
    and then runs the original method. The class methods come back when the block ends.

    Yields
    ------
    list of tuple
        The calls, in order. Each item is ``(interpolator, name, points, vectors, w)``.
    """
    from loop_interpolation._p1interpolator import P1Interpolator
    from loop_interpolation._p2interpolator import P2Interpolator

    calls: list = []
    saved = []

    def wrap(original):
        def record(self, points, vectors, w=1.0, b=0, name="undefined", element_weighted=False):
            calls.append(
                (self, name, np.array(points), np.array(vectors), np.array(w, dtype=float))
            )
            return original(self, points, vectors, w, b, name, element_weighted)

        return record

    try:
        for cls in (P1Interpolator, P2Interpolator):
            saved.append((cls, cls.add_gradient_orthogonal_constraints))
            cls.add_gradient_orthogonal_constraints = wrap(saved[-1][1])
        yield calls
    finally:
        for cls, original in saved:
            cls.add_gradient_orthogonal_constraints = original


@contextlib.contextmanager
def _record_solves() -> Iterator[list]:
    """Wrap the CG solve functions of ``_solver_strategy``.

    The wrapper counts the CG iterations and keeps ``nodes`` (the unknowns), ``converged``
    and ``iterations`` of each solve. The module functions come back when the block ends.

    Yields
    ------
    list of dict
        The solves, in order.
    """
    from loop_interpolation import _solver_strategy

    solves: list = []
    saved = []

    def wrap(original):
        def record(system, rhs, *args, **kwargs):
            # The system is ``A`` or the normal matrix ``N``: its column count is the node count.
            count = [0]
            solver_kwargs = dict(args[1])
            solver_kwargs["callback"] = lambda _x: count.__setitem__(0, count[0] + 1)
            timing = args[2]
            result = original(system, rhs, args[0], solver_kwargs, timing, *args[3:], **kwargs)
            # With a position stop the solver counts the iterations itself.
            iterations = int(timing.get("cg_iterations", count[0]))
            solves.append(
                {
                    "nodes": int(system.shape[1]),
                    "converged": bool(result[1]),
                    "iterations": iterations,
                }
            )
            return result

        return record

    try:
        for name in ("solve_with_cg", "solve_with_cg_normal_equations"):
            saved.append((name, getattr(_solver_strategy, name)))
            setattr(_solver_strategy, name, wrap(saved[-1][1]))
        yield solves
    finally:
        for name, original in saved:
            setattr(_solver_strategy, name, original)


def _recipe(case: str, method: str, sample_rule: str | None) -> dict:
    """Make the recipe of a case with the method on each fault.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``PLI`` or ``P2``.
    sample_rule : str or None
        Value of ``orthogonal_sample_rule`` of each fault, or None to not set it.

    Returns
    -------
    dict
        The recipe.
    """
    recipe = read_recipe_file(CASE_FOLDER / case / "recipe.yaml")
    for item in recipe["model"]["features"]:
        if item["kind"] == "fault":
            item["settings"]["interpolatortype"] = method
            if sample_rule is not None:
                item["settings"]["orthogonal_sample_rule"] = sample_rule
    return recipe


def _table(table: np.ndarray, cols: int) -> dict:
    """Return a data table as ``cols`` and row-major ``values``.

    Parameters
    ----------
    table : numpy.ndarray
        The table. It can have no row.
    cols : int
        The column count of the table family.

    Returns
    -------
    dict
        The column count and the values.
    """
    table = np.asarray(table, dtype=float).reshape(-1, cols)
    return {"cols": cols, "values": table.ravel()}


def _support(interpolator: object) -> dict:
    """Return the support numbers of an interpolator.

    Parameters
    ----------
    interpolator : object
        A built P1 or P2 interpolator.

    Returns
    -------
    dict
        The ``origin``, ``step``, ``cells``, ``n_nodes``, ``n_elements`` and ``nodes``.
    """
    support = interpolator.support
    n = int(support.n_nodes)
    picks = [0, n // 2, n - 1]
    # The ``origin`` attribute of a P2 support can differ from its nodes. Node 0 is the
    # origin of the mesh.
    return {
        "origin": np.asarray(support.nodes)[0],
        "step": support.step_vector,
        "cells": support.nsteps_cells,
        "n_nodes": n,
        "n_elements": int(support.n_elements),
        "nodes": np.asarray(support.nodes)[picks],
    }


def _geometry(builder: object) -> dict:
    """Return the geometry of a fault builder, as the fault files of spec 019.

    Parameters
    ----------
    builder : FaultBuilder
        The builder.

    Returns
    -------
    dict
        The ``center``, ``normal``, ``slip``, ``strike`` and the 3 axes.
    """
    return {
        "center": builder.fault_centre,
        "normal": builder.fault_normal_vector,
        "slip": builder.fault_slip_vector,
        "strike": builder.fault_strike_vector,
        "major_axis": builder.fault_major_axis,
        "minor_axis": builder.fault_minor_axis,
        "intermediate_axis": builder.fault_intermediate_axis,
    }


def _content(
    model: GeologicalModel, fault: str, method: str, sample_rule: str | None, calls: list
) -> dict:
    """Make the content of the file of one built fault.

    Parameters
    ----------
    model : GeologicalModel
        The model. The fault is built.
    fault : str
        Name of the fault.
    method : str
        ``PLI`` or ``P2``.
    sample_rule : str or None
        ``orthogonal_sample_rule`` of the fault.
    calls : list of tuple
        The recorded calls of ``add_gradient_orthogonal_constraints``.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    builder = model[fault].builder
    interpolators = [builder.builders[c].interpolator for c in range(3)]
    index = model.feature_name_index[fault]
    prefix = f"{fault}__"
    jobs = []
    for coordinate, interpolator in enumerate(interpolators):
        orthogonal = []
        for owner, name, points, _vectors, weight in calls:
            if owner is not interpolator:
                continue
            reference = int(name[len(prefix) :].split("_")[0])
            orthogonal.append(
                {
                    "reference": {"fault": index, "coordinate": reference},
                    "points": points,
                    "weight": weight,
                }
            )
        jobs.append(
            {
                "coordinate": coordinate,
                "value": _table(interpolator.get_value_constraints(), 5),
                "gradient": _table(interpolator.get_gradient_constraints(), 7),
                "normal": _table(interpolator.get_norm_constraints(), 7),
                "tangent": _table(interpolator.get_tangent_constraints(), 7),
                "orthogonal": orthogonal,
            }
        )
    support = interpolators[0].support
    return fixtures._plain(
        {
            "feature": fault,
            "method": method,
            "geometry": _geometry(builder),
            "support": _support(interpolators[0]),
            "barycentres": np.asarray(support.barycentre)[:10],
            "jobs": jobs,
            "order": ORDER[method],
            "sample_rule": sample_rule,
        }
    )


def _check_solves(case: str, solves: list) -> dict:
    """Check the solves of a case and sort them by fault and coordinate.

    A solve that does not converge, or that needs more than ``10 * nodes`` iterations, is
    an error: such a reference is not a reference (FR-007).

    Parameters
    ----------
    case : str
        Name of the case folder.
    solves : list of dict
        The recorded solves, in order.

    Returns
    -------
    dict
        ``(fault, coordinate)`` -> ``{"nodes", "converged", "iterations"}``.

    Raises
    ------
    RuntimeError
        If the solves are not 3 for each fault, or one does not converge or needs too many
        iterations.
    """
    faults = fixtures.FAULT_CASES[case]
    if len(solves) != 3 * len(faults):
        raise RuntimeError(f"{case}: {len(solves)} solves for {len(faults)} faults, not 3 each")
    sorted_solves = {}
    for i, solve in enumerate(solves):
        key = (faults[i // 3], i % 3)
        sorted_solves[key] = solve
        if not solve["converged"] or solve["iterations"] > 10 * solve["nodes"]:
            raise RuntimeError(
                f"{case} {key[0]} coordinate {key[1]}: converged={solve['converged']}, "
                f"iterations={solve['iterations']}, limit 10 * nodes={10 * solve['nodes']}"
            )
    return sorted_solves


def build_case(case: str, method: str, sample_rule: str | None = None) -> tuple:
    """Build the faults of a case with Python and make the content of their files.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``PLI`` or ``P2``.
    sample_rule : str, optional
        ``orthogonal_sample_rule`` of the faults. The default is None.

    Returns
    -------
    tuple
        The built model and a dict of fault name -> content of its file.
    """
    model, contents, _solves = _build(case, method, sample_rule)
    return model, contents


def _build(case: str, method: str, sample_rule: str | None = None) -> tuple:
    """Build the faults of a case, check the solves and make the content of the files.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``PLI`` or ``P2``.
    sample_rule : str, optional
        ``orthogonal_sample_rule`` of the faults. The default is None.

    Returns
    -------
    tuple
        The built model, a dict of fault name -> content of its file and the checked solves
        (see ``_check_solves``).
    """
    recipe = _recipe(case, method, sample_rule)
    with _record_orthogonal() as calls, _record_solves() as solves:
        model = model_from_recipe(GeologicalModel, recipe, base_path=CASE_FOLDER / case)
        for fault in fixtures.FAULT_CASES[case]:
            model[fault].builder.update()
    checked = _check_solves(case, solves)
    return (
        model,
        {
            fault: _content(model, fault, method, sample_rule, calls)
            for fault in fixtures.FAULT_CASES[case]
        },
        checked,
    )


def file_names() -> list:
    """Return the names of all fault files, without the failed files.

    Returns
    -------
    list of str
        The names ``<case>__<fault>__<method>`` and the ``gauss4`` names.
    """
    names = [
        f"{case}__{fault}__{method}"
        for case in MESH_CASES
        for method in METHODS
        for fault in fixtures.FAULT_CASES[case]
    ]
    names += [
        f"{GAUSS_CASE}__{fault}__{m}_gauss4"
        for m in METHODS
        for fault in fixtures.FAULT_CASES[GAUSS_CASE]
    ]
    return sorted(names)


def _write(path: pathlib.Path, content: dict) -> None:
    """Write a JSON file.

    Parameters
    ----------
    path : pathlib.Path
        The file.
    content : dict
        The content.
    """
    path.write_text(json.dumps(content, allow_nan=False) + "\n")


def _run(case: str, method: str, sample_rule: str | None, out: pathlib.Path, force: bool) -> int:
    """Write the files of one case, one method and one sample rule.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``PLI`` or ``P2``.
    sample_rule : str or None
        ``orthogonal_sample_rule`` of the faults.
    out : pathlib.Path
        Output folder.
    force : bool
        If true, write a file that exists.

    Returns
    -------
    int
        1 if Python failed, else 0.
    """
    suffix = "" if sample_rule is None else f"_{sample_rule}"
    paths = {
        fault: out / f"{case}__{fault}__{method}{suffix}.json"
        for fault in fixtures.FAULT_CASES[case]
    }
    if not force and all(path.exists() for path in paths.values()):
        return 0
    try:
        _model, contents = build_case(case, method, sample_rule)
    except Exception as error:  # noqa: BLE001 - the error text goes in the file
        _write(
            out / f"{case}__{method}{suffix}.failed.json",
            {"case": case, "method": method, "error": f"{type(error).__name__}: {error}"},
        )
        print(f"failed {case} {method}{suffix}: {error}")
        return 1
    for fault, path in paths.items():
        if force or not path.exists():
            _write(path, contents[fault])
            print(f"wrote {path.name}")
    return 0


def _grid(lower: np.ndarray, upper: np.ndarray) -> np.ndarray:
    """Return the cell centres of a grid of ``GRID`` cells, x slowest.

    Parameters
    ----------
    lower : numpy.ndarray
        The lower corner of the box, shape (3,).
    upper : numpy.ndarray
        The upper corner of the box, shape (3,).

    Returns
    -------
    numpy.ndarray
        The points, shape (``prod(GRID)``, 3).
    """
    axes = [lo + (np.arange(n) + 0.5) * (hi - lo) / n for lo, hi, n in zip(lower, upper, GRID)]
    x, y, z = np.meshgrid(*axes, indexing="ij")
    return np.column_stack([x.ravel(), y.ravel(), z.ravel()])


def _arrays(model: GeologicalModel, case: str, faults: list) -> dict:
    """Make the arrays of the ``.npz`` file of a built case.

    Parameters
    ----------
    model : GeologicalModel
        The model. The faults are built.
    case : str
        Name of the case folder.
    faults : list of str
        The names of the faults.

    Returns
    -------
    dict
        The arrays, with the keys that the module docstring gives.
    """
    box = model.bounding_box
    model_points = _grid(np.asarray(box.origin), np.asarray(box.maximum))
    arrays = {"model_points": model_points}
    for fault in faults:
        # The world box of the support is the extent of its nodes. For P2 it is the model
        # box with the buffer.
        nodes = np.asarray(model[fault].builder.builders[0].interpolator.support.nodes)
        points = _grid(nodes.min(axis=0), nodes.max(axis=0))
        arrays[f"points::{fault}"] = points
        for c in range(3):
            arrays[f"frame::{fault}::{c}"] = np.asarray(
                model[fault][c].evaluate_value(points), dtype=float
            )
        arrays[f"displacement::{fault}"] = np.asarray(
            model[fault].evaluate_displacement(model_points), dtype=float
        )
    if case in IDS_CASES:
        arrays["ids"] = np.asarray(model.evaluate_model(model_points))
    return arrays


def _run_npz(case: str, method: str, out: pathlib.Path, force: bool) -> int:
    """Write the ``.npz`` file of one case and one method, and the missing JSON files.

    Parameters
    ----------
    case : str
        Name of the case folder.
    method : str
        ``PLI`` or ``P2``.
    out : pathlib.Path
        Output folder.
    force : bool
        If true, write the ``.npz`` file when it exists.

    Returns
    -------
    int
        1 if Python failed, else 0.
    """
    path = out / f"{case}__{method}.npz"
    if path.exists() and not force:
        return 0
    faults = fixtures.FAULT_CASES[case]
    try:
        model, contents, solves = _build(case, method)
        arrays = _arrays(model, case, faults)
        for (fault, c), solve in solves.items():
            arrays[f"iterations::{fault}::{c}"] = np.array(solve["iterations"])
            arrays[f"nodes::{fault}"] = np.array(solve["nodes"])
    except Exception as error:  # noqa: BLE001 - the error text goes in the file
        _write(
            out / f"{case}__{method}.failed.json",
            {"case": case, "method": method, "error": f"{type(error).__name__}: {error}"},
        )
        print(f"failed {case} {method}: {error}")
        return 1
    for fault in faults:
        json_path = out / f"{case}__{fault}__{method}.json"
        if not json_path.exists():
            _write(json_path, contents[fault])
            print(f"wrote {json_path.name}")
    np.savez_compressed(path, **arrays)
    print(f"wrote {path.name}")
    for fault in faults:
        for c in range(3):
            if not np.isfinite(arrays[f"frame::{fault}::{c}"]).any():
                print(f"warning {case} {method}: no finite value for {fault} frame {c}")
        displacement = arrays[f"displacement::{fault}"]
        if not (np.isfinite(displacement) & (displacement != 0)).any():
            print(f"warning {case} {method}: no displacement of {fault} is finite and not 0")
    return 0


def main(out: pathlib.Path = OUT, force: bool = False, npz: bool = False) -> int:
    """Write the reference files.

    Parameters
    ----------
    out : pathlib.Path, optional
        Output folder.
    force : bool, optional
        If true, write the files that exist.
    npz : bool, optional
        If true, write the solved ``.npz`` files (one build for each case and method) and
        not the ``gauss4`` files.

    Returns
    -------
    int
        The number of cases that Python failed to build.
    """
    out.mkdir(parents=True, exist_ok=True)
    failed = 0
    if npz:
        for case in MESH_CASES:
            for method in METHODS:
                failed += _run_npz(case, method, out, force)
        return failed
    for case in MESH_CASES:
        for method in METHODS:
            failed += _run(case, method, None, out, force)
    for method in METHODS:
        failed += _run(GAUSS_CASE, method, "gauss4", out, force)
    return failed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--force", action="store_true", help="write the files that exist")
    parser.add_argument("--npz", action="store_true", help="write the solved .npz files")
    args = parser.parse_args()
    sys.exit(0 if main(force=args.force, npz=args.npz) == 0 else 1)
