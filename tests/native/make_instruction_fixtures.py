"""Write the reference jobs of the foliation build for the Rust tests.

For each case of ``CASES`` this script loads the recipe with Python, makes the
job of the foliation with ``make_job`` (no build before) and writes
``<case>.json`` in ``packages/loop_model_core/tests/data/instructions``.

For each foliation of ``CUT_CASES`` it writes ``<case>__<feature>.json``. This
file has the key ``cuts``: for each region of the foliation, in order, the
``source`` feature, the ``value`` and the side to ``keep`` (``above`` or
``below``). The script removes the regions before it makes the job.

For each fault of ``FAULT_CASES`` it writes ``<case>__<fault>.json``. The script
makes the fault jobs with ``make_fault_jobs`` (no solve). The keys are:

- ``feature``, ``geometry`` (``center``, ``normal``, ``slip``, ``strike``,
  ``major_axis``, ``minor_axis`` and ``intermediate_axis`` of the ``FaultBuilder``).
- ``order``: the coordinates in solve order, from the orthogonality references.
- ``cuts``: as for the foliations. The script removes the regions of the 3
  members before it makes the jobs.
- ``displacement``, ``profile`` and ``steps`` of the fault shell.
- ``scaled_fallback_row``: true if the raw data of the fault has no coordinate 0
  normal row. The script then multiplies ``nx, ny, nz`` of the builder table by 4.
- ``jobs``: the 3 jobs. Each job has the keys of a foliation job file and
  ``orthogonal``, a list of ``coordinate``, ``points``, ``weight`` and ``scale``.
  The ``settings`` of a job also hold ``rtol`` and ``atol`` of the recipe
  ``solver_kwargs``. The Python native jobs drop them.

``rotated_box.json`` is the support grid and the data tables of an FDI
interpolator for a box with a rotation. It also holds the recipe of that model.
Its keys are ``recipe``, ``feature``, the support keys and ``data``.

The keys of a job file are:

- ``feature``, ``method`` (``fdi`` or ``pli``) and ``settings``.
- ``support`` (``grid`` or ``tetra_p1``), ``origin``, ``step``, ``cells``
  (number of cells on each axis), ``local_origin`` and ``rotation``.
- ``data``: for each table ``cols`` and the row-major ``values``.
- ``selections``: ``rows`` and ``weights`` of each family. ``interface`` is
  null or ``[rows, weight]``. ``pair_bound`` has ``a``, ``b``, ``lower``,
  ``upper`` and ``weights``.
- ``regularisation``, ``border`` and ``mesh_weights`` (null for ``fdi``).
- ``directional`` (list of terms) and ``ridge_factor``.

A NaN value is null.

Run it from the repository root:
``python tests/native/make_instruction_fixtures.py``
"""

from __future__ import annotations

import json
import math
import pathlib
import sys

import numpy as np

from LoopStructural.modelling.core import _native_build
from LoopStructural.modelling.core._recipe_io import read_recipe_file
from LoopStructural.modelling.core._recipe_loader import model_from_recipe
from LoopStructural.modelling.core.geological_model import GeologicalModel

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASE_FOLDER = ROOT / "tests" / "model_golden" / "cases"
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "instructions"
# Name of the case folder -> name of the foliation.
CASES = {
    "an_dipping_plane": "strati",
    "an_flat_layers": "strati",
    "ex_advanced_1_map_foliation": "supergroup_0",
    "ex_advanced_3_local_weights_a": "strati",
    "ex_basic_2_surface_modelling": "strati",
    "ex_fold_1_foliation": "s0",
}
#: Name of the case folder -> names of the foliations that have cuts.
CUT_CASES = {
    "an_erosional_unconformity": ("upper", "lower"),
    "ex_basic_4_multiple_groups": ("strati2", "strati"),
    "ex_basic_5_using_stratigraphic_column": ("strati2", "strati"),
    "ex_advanced_1_map_processor": ("supergroup_0",),
}
#: Name of the case folder -> names of the faults.
FAULT_CASES = {
    "an_fault_throw": ["fault"],
    "an_fault_tip": ["fault"],
    "ex_fault_1_fault_only": ["fault"],
    "ex_fault_1_faulted_intrusion": ["fault"],
    "ex_fault_3_default_displacement": ["fault"],
    "ex_fault_3_drag_displacement": ["fault"],
    "ex_fault_4_minor_axis_3": ["fault"],
    "ex_fault_4_minor_axis_6": ["fault"],
    "ex_advanced_1_map_with_faults": [
        "Fault_2997",
        "Fault_3496",
        "Fault_3498",
        "Fault_7439",
        "Fault_12647",
        "Fault_12658",
    ],
    "ex_basic_6_unconformities_and_faults": ["fault"],
    "ex_basic_7_fault_parameters_a": ["fault"],
    "ex_basic_7_fault_parameters_b": ["fault"],
    "ex_basic_7_fault_parameters_c": ["fault"],
    "ex_basic_7_fault_parameters_d": ["fault"],
}
NAMES = sorted(
    [*CASES, "rotated_box"]
    + [f"{case}__{feature}" for case, features in CUT_CASES.items() for feature in features]
    + [f"{case}__{fault}" for case, faults in FAULT_CASES.items() for fault in faults]
)


def _plain(value: object) -> object:
    """Change a value to its JSON form.

    Parameters
    ----------
    value : object
        A number, a string, None, or a dict, list or array of these.

    Returns
    -------
    object
        The value with lists for arrays and None for NaN.
    """
    if isinstance(value, dict):
        return {key: _plain(item) for key, item in value.items()}
    if isinstance(value, np.ndarray):
        value = value.tolist()
    elif isinstance(value, np.generic):
        value = value.item()
    if isinstance(value, (list, tuple)):
        return [_plain(item) for item in value]
    if isinstance(value, float) and math.isnan(value):
        return None
    return value


def _support(job: dict) -> dict:
    """Return the support of a job.

    Parameters
    ----------
    job : dict
        The job of ``make_job``.

    Returns
    -------
    dict
        The support type, origin, step, cells, local origin and rotation.
    """
    mesh = job["mesh"]
    if mesh is None:
        grid = job["grid"]
        kind, origin, step = "grid", grid["origin"], grid["step_vector"]
        cells = [n - 1 for n in grid["nsteps"]]  # nsteps is the node count
        local_origin, rotation = grid["local_origin"], grid["local_rotation"]
    else:
        support = mesh["support"]
        search = support["search"]["cells"]
        kind = f"tetra_p{support['order']}"
        origin, step = search["origin"], search["step_vector"]
        cells = search["nsteps_cells"]
        local_origin, rotation = support["local_origin"], support["local_rotation"]
    return {
        "support": kind,
        "origin": origin,
        "step": step,
        "cells": cells,
        "local_origin": local_origin,
        "rotation": rotation,
    }


def _tables(job: dict) -> dict:
    """Return the data tables of a job.

    Parameters
    ----------
    job : dict
        The job of ``make_job``.

    Returns
    -------
    dict
        For each table the column count and the row-major values.
    """
    return {
        family: {"cols": table.shape[1], "values": table.ravel()}
        for family, table in job["data"].items()
    }


def _job(model: GeologicalModel, feature: str) -> dict:
    """Make the job of one foliation of a model that is not built.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    feature : str
        Name of the foliation.

    Returns
    -------
    dict
        The job.
    """
    return _native_build.make_job(model[feature], None, model.feature_name_index[feature])


def _load(name: str) -> GeologicalModel:
    """Load the model of one case. The model is not built.

    Parameters
    ----------
    name : str
        Name of the case folder.

    Returns
    -------
    GeologicalModel
        The model.
    """
    folder = CASE_FOLDER / name
    return model_from_recipe(
        GeologicalModel, read_recipe_file(folder / "recipe.yaml"), base_path=folder
    )


def _content(job: dict, feature: str) -> dict:
    """Make the content of a job file from a job.

    Parameters
    ----------
    job : dict
        The job of ``make_job`` or ``make_fault_jobs``.
    feature : str
        Name of the feature of the job.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    inputs, mesh = job["inputs"], job["mesh"]
    selections = ("value", "gradient", "normal", "tangent", "interface", "value_bound")
    return _plain(
        {
            "feature": feature,
            "method": "fdi" if mesh is None else "pli",
            "settings": inputs["settings"],
            **_support(job),
            "data": _tables(job),
            "selections": {key: inputs[key] for key in (*selections, "pair_bound")},
            "regularisation": inputs["regularisation"],
            "border": inputs["border"],
            "directional": inputs["directional"],
            "ridge_factor": inputs["ridge_factor"],
            "mesh_weights": None if mesh is None else mesh["weights"],
        }
    )


def _reference(model: GeologicalModel, feature: str) -> dict:
    """Make the reference job of one foliation.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    feature : str
        Name of the foliation.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    return _content(_job(model, feature), feature)


def build_case(name: str) -> dict:
    """Make the reference job of one case.

    Parameters
    ----------
    name : str
        Name of the case folder.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    return _reference(_load(name), CASES[name])


def build_cut_case(name: str, feature: str) -> dict:
    """Make the reference job and the cuts of one foliation.

    The job holds no region: the cuts of the foliation are removed first.
    Nothing is solved.

    Parameters
    ----------
    name : str
        Name of the case folder.
    feature : str
        Name of the foliation.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    model = _load(name)
    regions = model[feature].regions
    cuts = [
        {"source": r.parent.name, "value": r.value, "keep": "below" if r.sign else "above"}
        for r in regions
    ]
    regions.clear()
    return {**_reference(model, feature), "cuts": _plain(cuts)}


def _solve_order(jobs: list) -> list:
    """Return the coordinates of a fault in solve order.

    A coordinate comes after the coordinates of its orthogonality references.

    Parameters
    ----------
    jobs : list of dict
        The 3 jobs of ``make_fault_jobs``.

    Returns
    -------
    list of int
        The coordinates, in solve order.
    """
    after = {c: {o["reference"]["coordinate"] for o in jobs[c]["orthogonal"]} for c in range(3)}
    order: list = []
    while len(order) < 3:
        order.append(next(c for c in range(3) if c not in order and after[c] <= set(order)))
    return order


def build_fault_case(name: str, fault: str) -> dict:
    """Make the reference jobs of one fault.

    The jobs hold no region: the cuts of the fault are removed first. Nothing is
    solved.

    Parameters
    ----------
    name : str
        Name of the case folder.
    fault : str
        Name of the fault.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    model = _load(name)
    feature = model[fault]
    builder = feature.builder
    cuts = [
        {"source": r.parent.name, "value": r.value, "keep": "below" if r.sign else "above"}
        for r in feature[0].regions
    ]
    for coordinate in range(3):
        feature[coordinate].regions.clear()
    raw = model.data[model.data["feature_name"] == fault]
    scaled = not raw["nx"].notna().any()
    if scaled:
        table = builder.builders[0].data
        table[["nx", "ny", "nz"]] = table[["nx", "ny", "nz"]] * 4
    shell, jobs = _native_build.make_fault_jobs(feature, None, model.feature_name_index[fault])
    files = []
    for coordinate, job in enumerate(jobs):
        content = _content(job, job["name"])
        kwargs = builder.builders[coordinate].build_arguments.get("solver_kwargs") or {}
        content["settings"].update({k: kwargs[k] for k in ("rtol", "atol") if k in kwargs})
        content["orthogonal"] = [
            {
                "coordinate": o["reference"]["coordinate"],
                "points": o["points"],
                "weight": o["weight"],
                "scale": o["scale"],
            }
            for o in job["orthogonal"]
        ]
        files.append(content)
    geometry = {
        "center": builder.fault_centre,
        "normal": builder.fault_normal_vector,
        "slip": builder.fault_slip_vector,
        "strike": builder.fault_strike_vector,
        "major_axis": builder.fault_major_axis,
        "minor_axis": builder.fault_minor_axis,
        "intermediate_axis": builder.fault_intermediate_axis,
    }
    return _plain(
        {
            "feature": fault,
            "geometry": geometry,
            "order": _solve_order(jobs),
            "cuts": cuts,
            "displacement": shell["displacement"],
            "profile": shell["profile"],
            "steps": shell["steps"],
            "scaled_fallback_row": scaled,
            "jobs": files,
        }
    )


def _rotated_recipe() -> dict:
    """Return a small FDI recipe whose box has a rotation of 30 degrees about z.

    Returns
    -------
    dict
        The recipe.
    """
    c, s = math.cos(math.pi / 6), math.sin(math.pi / 6)
    columns = ["X", "Y", "Z", "val", "nx", "ny", "nz", "feature_name"]
    rows = [
        [1100.0, 2100.0, 100.0, 0.0, None, None, None, "strati"],
        [1300.0, 2200.0, 300.0, 200.0, None, None, None, "strati"],
        [1200.0, 2300.0, 200.0, None, 1.0, 0.0, 1.0, "strati"],
    ]
    return {
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 2,
        "model": {
            "bounding_box": {
                "origin": [1000.0, 2000.0, 0.0],
                "maximum": [1900.0, 2600.0, 400.0],
                "nsteps": [10, 10, 10],
                "local_origin": [1000.0, 2000.0, 0.0],
                "local_rotation": [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
            },
            "data_source": {"kind": "inline", "dataframe": {"columns": columns, "data": rows}},
            "features": [
                {
                    "kind": "foliation",
                    "name": "strati",
                    "settings": {"interpolatortype": "FDI", "nelements": 2000, "buffer": 0.3},
                    "cut_by": [],
                    "faults": [],
                    "regions": [],
                }
            ],
            "position_tolerance": None,
            "stratigraphic_column": {"elements": [], "group_mapping": {}},
            "unconformities": [],
        },
    }


def build_rotated_box() -> dict:
    """Make the reference grid and data tables of the rotated box.

    Returns
    -------
    dict
        The recipe, the feature name, the support grid and the data tables.
    """
    recipe = _rotated_recipe()
    job = _job(model_from_recipe(GeologicalModel, recipe), "strati")
    return _plain({"recipe": recipe, "feature": "strati", **_support(job), "data": _tables(job)})


def build(name: str) -> dict:
    """Make the content of one file.

    Parameters
    ----------
    name : str
        A name of ``NAMES``.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    if name == "rotated_box":
        return build_rotated_box()
    if "__" in name:
        case, feature = name.split("__")
        if feature in FAULT_CASES.get(case, ()):
            return build_fault_case(case, feature)
        return build_cut_case(case, feature)
    return build_case(name)


def main(out: pathlib.Path = OUT) -> int:
    """Write one JSON file for each name of ``NAMES``.

    Parameters
    ----------
    out : pathlib.Path, optional
        The output folder.

    Returns
    -------
    int
        0 when the files are written.
    """
    out.mkdir(parents=True, exist_ok=True)
    for name in NAMES:
        text = json.dumps(build(name), allow_nan=False, separators=(",", ":"))
        (out / f"{name}.json").write_text(text + "\n", encoding="utf-8")
    print(f"wrote {len(NAMES)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
