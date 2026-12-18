"""Write the reference jobs of the foliation build for the Rust tests.

For each case of ``CASES`` this script loads the recipe with Python, makes the
job of the foliation with ``make_job`` (no build before) and writes
``<case>.json`` in ``packages/loop_model_core/tests/data/instructions``.

For each foliation of ``CUT_CASES`` it writes ``<case>__<feature>.json``. This
file has the key ``cuts``: for each region of the foliation, in order, the
``source`` feature, the ``value`` and the side to ``keep`` (``above`` or
``below``). The script removes the regions before it makes the job.

For each foliation of ``FAULTED_CASES`` it writes ``<case>__<feature>.json`` with the key
``order`` (the fault names) and ``cuts``. The script solves the faults, and the sources
of their cuts, with Python and writes only their fields to
``<case>__faults.fields.npz`` (the format of ``save_solved_fields``, with the digest of
the recipe). If this file exists, the script loads it and does not solve. The job of the
foliation is made with those fields. The regions of the faults stay, because the domain
growth reads them. The ``settings`` of the job also hold ``rtol`` and ``atol`` of the
recipe. ``an_fault_throw__strati_pli`` is the same foliation with the method PLI.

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

The script also writes 7 files of ``EXTRA_CASES`` for the cases that no golden recipe
gives (SC-004, SC-009):

- ``ex_fault_3_drag_displacement__profile.json``: ``feature``, ``displacement``, the
  ``gx`` values (``linspace(-2, 2, 81)``) and ``values``, the Python profile at those
  ``gx`` (``gy`` and ``gz`` are 0) times the displacement. ``rank_deficient`` has the
  ``constraints``, ``lim``, ``w`` (the numpy coefficients) and ``values`` of a cubic with
  a rank 2 constraint set. ``underdetermined`` has 2 constraints and the ``error`` text
  of Python.
- ``an_fault_throw__anisotropy.json``: the content of a fault file (anisotropy 0) with
  the 2 analytic entries removed from the orthogonal features, and ``anisotropy``: for
  each entry the ``name``, ``direction`` (``evaluate_gradient`` of the Python feature),
  ``weight``, ``scale`` and ``step``. The ``recipe`` is the case recipe with the 2
  weights (1.0 and 0.5) and inline data.
- ``ex_fault_4_minor_axis_3__updates.json``: ``updates`` (minor axis and centre),
  ``recipe`` (all derived geometry items as settings, the 2 new values, anisotropy 0,
  no update) and the content of a fault file of that recipe.
- ``onlap_domain__domain_surface.json``: the job of the domain fault ``domain_surface`` of
  the model ``onlap_domain`` (``tests/fault_evaluation/models.py``, no solve).
- ``inline_fault_points_pitch.json`` and ``inline_fault_force_mesh.json``: ``recipe``
  (with inline data) and the content of a fault file. They use ``points: true`` with
  ``fault_pitch``, and ``force_mesh_geometry: true``.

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

import importlib.util
import json
import math
import pathlib
import sys

import numpy as np
import pandas as pd
from loop_interpolation._discrete_interpolator import EQUALITY_WEIGHT

from LoopStructural.modelling.core import _native_build
from LoopStructural.modelling.core._recipe_io import (
    _structured_info,
    read_recipe_file,
    recipe_digest,
)
from LoopStructural.modelling.core._recipe_loader import model_from_recipe
from LoopStructural.modelling.core.geological_model import GeologicalModel
from LoopStructural.modelling.features.fault._fault_function import CubicFunction

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASE_FOLDER = ROOT / "tests" / "model_golden" / "cases"
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "instructions"
# The folder of a new solved fault fields file that `_faulted_model` writes when the case
# has no file in OUT. A test sets it to a temporary folder, so that a test run does not
# write into the test data.
FIELDS_OUT = OUT
# Name of the case folder -> name of the foliation.
CASES = {
    "an_dipping_plane": "strati",
    "an_domain_fault": "dfault",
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
    "ex_fault_2_fault_network": ["fault_1", "fault_2"],
    "an_fault_splay": ["fault_a", "fault_b"],
}
#: Name of the case folder -> names of the foliations that have faults.
FAULTED_CASES = {
    "an_fault_throw": ["strati"],
    "an_fault_tip": ["strati"],
    "ex_fault_1_faulted_intrusion": ["strati"],
    "ex_fault_3_default_displacement": ["strati"],
    "ex_fault_3_drag_displacement": ["strati"],
    "ex_fault_4_minor_axis_3": ["strati"],
    "ex_fault_4_minor_axis_6": ["strati"],
    "ex_advanced_1_map_with_faults": ["supergroup_0"],
    "ex_basic_6_unconformities_and_faults": ["strati", "strati3", "nconf", "strati4"],
    "ex_basic_7_fault_parameters_a": ["strati", "strati3", "nconf", "strati4"],
    "ex_basic_7_fault_parameters_b": ["strati", "strati3", "nconf", "strati4"],
    "ex_basic_7_fault_parameters_c": ["strati", "strati3", "nconf", "strati4"],
    "ex_basic_7_fault_parameters_d": ["strati", "strati3", "nconf", "strati4"],
}
#: Names of the files that no golden recipe gives.
EXTRA_CASES = (
    "an_fault_throw__strati_pli",
    "ex_fault_3_drag_displacement__profile",
    "an_fault_throw__anisotropy",
    "ex_fault_4_minor_axis_3__updates",
    "inline_fault_points_pitch",
    "inline_fault_force_mesh",
    "onlap_domain__domain_surface",
)
NAMES = sorted(
    [*CASES, *EXTRA_CASES, "rotated_box"]
    + [f"{case}__{feature}" for case, features in CUT_CASES.items() for feature in features]
    + [f"{case}__{fault}" for case, faults in FAULT_CASES.items() for fault in faults]
    + [f"{case}__{feature}" for case, features in FAULTED_CASES.items() for feature in features]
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


def _job(model: GeologicalModel, feature: str, faults: tuple = ()) -> dict:
    """Make the job of one foliation of a model that is not built.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    feature : str
        Name of the foliation.
    faults : tuple of str, optional
        Names of the built faults of the model. Their model index is the index in the job.

    Returns
    -------
    dict
        The job.
    """
    pending = {id(model[f]): (model[f], model.feature_name_index[f]) for f in faults}
    return _native_build.make_job(model[feature], None, model.feature_name_index[feature], pending)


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


def _reference(model: GeologicalModel, feature: str, faults: tuple = ()) -> dict:
    """Make the reference job of one foliation.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    feature : str
        Name of the foliation.
    faults : tuple of str, optional
        Names of the built faults of the model.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    return _content(_job(model, feature, faults), feature)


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


def _fault_reference(model: GeologicalModel, fault: str) -> dict:
    """Make the reference jobs of one fault of a model that is not built.

    The jobs hold no region: the cuts of the fault are removed first. Nothing is
    solved.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    fault : str
        Name of the fault.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    feature = model[fault]
    builder = feature.builder
    cuts = [
        {"source": r.parent.name, "value": r.value, "keep": "below" if r.sign else "above"}
        for r in feature[0].regions
        if hasattr(r, "value")
    ]
    for coordinate in range(3):
        feature[coordinate].regions.clear()
    raw = model.data[model.data["feature_name"] == fault]
    scaled = "nx" not in raw or not raw["nx"].notna().any()
    if scaled:
        table = builder.builders[0].data
        table[["nx", "ny", "nz"]] = table[["nx", "ny", "nz"]] * 4
    pending = {
        id(host): (host, model.feature_name_index[host.name])
        for host, _, _ in builder.builders[0]._equality_constraints.values()
    }
    shell, jobs = _native_build.make_fault_jobs(
        feature, None, model.feature_name_index[fault], pending or None
    )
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


def _splay_reference(case: str, fault: str) -> list:
    """Make the splay references of one fault with Python.

    The model has the fields of its faults from the fields file. For each equality
    constraint (splay) of the first builder of the fault, the item holds the data
    that the splay region uses and the values of the equality rows.

    Parameters
    ----------
    case : str
        Name of the case folder.
    fault : str
        Name of the fault.

    Returns
    -------
    list of dict
        One item for each splay, with the keys ``host`` (name of the host fault),
        ``scale``, ``weight``, ``surface_points`` (the value-0 points of the data),
        ``junction`` (the value of the extension field at the surface point nearest
        to the surface), ``low_side`` (true if the median of the extension field is
        more than the junction), ``region_nodes`` (indices of the world nodes in the
        splay region) and ``values`` (the host values at those nodes, times the
        scale). A NaN value is ``None``, because the JSON file has no NaN.
    """
    model = _faulted_model(case)
    builder = model[fault].builder.builders[0]
    interpolator = builder.interpolator
    nodes = interpolator.local_to_world_points(interpolator.support.nodes)
    items = []
    for host, region, scale in builder._equality_constraints.values():
        rows = builder.data[["X", "Y", "Z", "val"]].to_numpy(float)
        pts = rows[rows[:, 3] == 0, :3]
        ext = host[2].evaluate_value(pts)
        surf = host[0].evaluate_value(pts)
        junction = ext[np.nanargmin(np.abs(surf))]
        region_nodes = np.flatnonzero(np.asarray(region(nodes), dtype=bool))
        values = np.asarray(host.evaluate_value(nodes[region_nodes]), dtype=float) * scale
        items.append(
            {
                "host": host.name,
                "scale": float(scale),
                "weight": float(EQUALITY_WEIGHT),
                "surface_points": pts,
                "junction": float(junction),
                "low_side": bool(np.nanmedian(ext) > junction),
                "region_nodes": region_nodes,
                "values": [None if math.isnan(v) else v for v in values.tolist()],
            }
        )
    return items


def build_fault_case(name: str, fault: str) -> dict:
    """Make the reference jobs of one fault of a golden case.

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
    content = _fault_reference(_load(name), fault)
    splay = _splay_reference(name, fault)
    return {**content, "splay": _plain(splay)} if splay else content


def _field_builders(model: GeologicalModel, faults: list) -> dict:
    """Return the builders of the faults and of the sources of their cuts.

    The sources of the cuts of a source are also in the result. An abut region is
    not a cut: it has no source in the result.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    faults : list of str
        Names of the faults.

    Returns
    -------
    dict
        Name of the builder -> the builder.
    """
    builders: dict = {}
    todo = [model[fault][c] for fault in faults for c in range(3)]
    while todo:
        feature = todo.pop()
        builder = getattr(feature, "builder", None)
        if builder is None or builder.name in builders:
            continue
        builders[builder.name] = builder
        todo.extend(r.parent for r in feature.regions if hasattr(r, "value"))
    return builders


def _fault_fields(case: str, faults: list, path: pathlib.Path) -> None:
    """Solve the faults and the sources of their cuts with Python and write their fields.

    The file has the format of ``save_solved_fields`` but only the fields of the
    faults and of the sources of their cuts. If the file exists, nothing is done.

    Parameters
    ----------
    case : str
        Name of the case folder.
    faults : list of str
        Names of the faults.
    path : pathlib.Path
        The ``.fields.npz`` file.
    """
    if path.exists():
        return
    model = _load(case)
    for builder in _field_builders(model, faults).values():
        builder.update()
    arrays: dict = {}
    fields: dict = {}
    for name, builder in _field_builders(model, faults).items():
        arrays[name] = np.asarray(builder.interpolator.c, dtype=np.float64)
        fields[name] = {
            "support_type": type(builder.interpolator.support).__name__,
            **_structured_info(builder.interpolator.support, arrays[name]),
        }
    metadata = {
        "schema": "LoopStructural.SolvedFields",
        "version": 1,
        "recipe_sha256": recipe_digest(read_recipe_file(CASE_FOLDER / case / "recipe.yaml")),
        "fields": fields,
        "folds": {},
    }
    arrays["__metadata__"] = np.asarray(json.dumps(metadata))
    np.savez_compressed(path, **arrays)


def _faulted_model(case: str, recipe: dict | None = None) -> GeologicalModel:
    """Load a model and set the fields of its faults from the fields file.

    Parameters
    ----------
    case : str
        Name of the case folder.
    recipe : dict, optional
        A recipe for the model. The default is the recipe of the case. The fields
        file is always the one of the case recipe.

    Returns
    -------
    GeologicalModel
        The model. Its faults and their cut sources are built, the other features
        are not.
    """
    folder = CASE_FOLDER / case
    original = read_recipe_file(folder / "recipe.yaml")
    model = model_from_recipe(GeologicalModel, recipe or original, base_path=folder)
    # The committed file is the input of the Rust tests: use it when it exists. A case
    # with no committed file gets a new file in FIELDS_OUT.
    path = OUT / f"{case}__faults.fields.npz"
    if not path.exists():
        path = FIELDS_OUT / f"{case}__faults.fields.npz"
    _fault_fields(case, FAULT_CASES[case], path)
    with np.load(path) as archive:
        metadata = json.loads(str(archive["__metadata__"]))
        assert metadata["recipe_sha256"] == recipe_digest(original), path
        for name, builder in _field_builders(model, FAULT_CASES[case]).items():
            interpolator = builder.interpolator
            info, support = metadata["fields"][name], interpolator.support
            support._origin = np.asarray(info["origin"], dtype=float)
            support._step_vector = np.asarray(info["step_vector"], dtype=float)
            support._nsteps = np.asarray(info["nsteps"], dtype=np.int64)
            if hasattr(support, "rotation_xy"):
                support.rotation_xy = np.asarray(info["rotation_xy"], dtype=float)
            support.onGeometryChange()
            interpolator.c = np.asarray(archive[name], dtype=np.float64)
            interpolator.up_to_date = True
            builder._up_to_date = True
    return model


def _faulted_reference(model: GeologicalModel, case: str, feature: str) -> dict:
    """Make the reference job, the fault order and the cuts of a faulted foliation.

    The job holds no region of a cut. The regions of the faults stay.

    Parameters
    ----------
    model : GeologicalModel
        The model, with the fields of its faults.
    case : str
        Name of the case folder.
    feature : str
        Name of the foliation.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    order = [fault.name for fault in model[feature].builder.faults]
    content = _reference(model, feature, tuple(FAULT_CASES[case]))
    kwargs = model[feature].builder.build_arguments.get("solver_kwargs") or {}
    content["settings"].update({k: kwargs[k] for k in ("rtol", "atol") if k in kwargs})
    return {**content, "order": order}


def build_faulted_case(name: str, feature: str, pli: bool = False) -> dict:
    """Make the reference job of one faulted foliation.

    Parameters
    ----------
    name : str
        Name of the case folder.
    feature : str
        Name of the foliation.
    pli : bool, optional
        If true, the foliation uses the method PLI.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    recipe = None
    if pli:
        recipe = read_recipe_file(CASE_FOLDER / name / "recipe.yaml")
        item = next(i for i in recipe["model"]["features"] if i["name"] == feature)
        item["settings"].update({"interpolatortype": "PLI", "nelements": 2000})
    model = _faulted_model(name, recipe)
    regions = model[feature].regions
    cuts = [
        {"source": r.parent.name, "value": r.value, "keep": "below" if r.sign else "above"}
        for r in regions
    ]
    regions.clear()
    return {**_faulted_reference(model, name, feature), "cuts": _plain(cuts)}


def _fault_recipe(case: str, settings: dict) -> dict:
    """Make the recipe of a golden fault case with inline data and new fault settings.

    Parameters
    ----------
    case : str
        Name of the case folder.
    settings : dict
        Items to set in the ``settings`` of the first fault. A value of None removes
        the item.

    Returns
    -------
    dict
        The recipe. Its data are inline and it has no geometry update.
    """
    folder = CASE_FOLDER / case
    recipe = read_recipe_file(folder / "recipe.yaml")
    frame = pd.read_csv(folder / "data.csv")
    rows = [[None if pd.isna(v) else v for v in row] for row in frame.to_numpy(object)]
    model = recipe["model"]
    model["data_source"] = {
        "kind": "inline",
        "dataframe": {"columns": list(frame.columns), "data": rows},
    }
    # The column has infinite limits, which JSON cannot hold. A fault does not use it.
    model["stratigraphic_column"] = {"elements": [], "group_mapping": {}}
    fault = next(item for item in model["features"] if item["kind"] == "fault")
    fault["geometry_updates"] = []
    for key, value in settings.items():
        if value is None:
            fault["settings"].pop(key, None)
        else:
            fault["settings"][key] = value
    return _plain(recipe)


def _inline_case(case: str, fault: str, settings: dict) -> dict:
    """Make the file of an inline fault fixture.

    Parameters
    ----------
    case : str
        Name of the case folder that gives the data and the other settings.
    fault : str
        Name of the fault.
    settings : dict
        Items to set in the ``settings`` of the fault.

    Returns
    -------
    dict
        The ``recipe`` and the content of a fault file.
    """
    recipe = _fault_recipe(case, settings)
    model = model_from_recipe(GeologicalModel, recipe)
    return {"recipe": recipe, **_fault_reference(model, fault)}


def build_profile_case() -> dict:
    """Make the references of the cubic profile (SC-009).

    Returns
    -------
    dict
        The Python profile of the drag case, a cubic with a rank deficient
        constraint set and a cubic with too few constraints.
    """
    model = _load("ex_fault_3_drag_displacement")
    fault = model["fault"]
    gx = np.linspace(-2.0, 2.0, 81)
    zeros = np.zeros_like(gx)
    values = fault.faultfunction(gx, zeros, zeros) * fault.displacement

    def cubic(constraints: list) -> CubicFunction:
        """Make a cubic with ``lim`` (-2, 2) from ``(type, x, y)`` constraints."""
        function = CubicFunction()
        for kind, x, y in constraints:
            (function.add_cstr if kind == "value" else function.add_grad)(x, y)
        function.set_lim(-2.0, 2.0)
        return function

    # 4 rows and rank 2: a value and a gradient at x = 0, each given 2 times.
    rank = [("value", 0.0, -1.0), ("gradient", 0.0, 0.5)] * 2
    function = cubic(rank)
    function.solve()
    few = [("value", 0.0, -1.0), ("gradient", 0.0, 0.0)]
    try:
        cubic(few).solve()
        error = None
    except ValueError as exc:
        error = str(exc)
    return _plain(
        {
            "feature": "fault",
            "displacement": fault.displacement,
            "gx": gx,
            "values": values,
            "rank_deficient": {
                "constraints": [{"type": k, "x": x, "y": y} for k, x, y in rank],
                "lim": [-2.0, 2.0],
                "w": function.w,
                "values": function(gx),
            },
            "underdetermined": {
                "constraints": [{"type": k, "x": x, "y": y} for k, x, y in few],
                "error": error,
            },
        }
    )


def build_anisotropy_case() -> dict:
    """Make the references of the fault anisotropy rows (SC-004).

    The 2 analytic entries are removed from the orthogonal features of coordinate 0
    before the jobs, because the native jobs cannot refer to them.

    Returns
    -------
    dict
        The ``recipe``, the content of a fault file and ``anisotropy``.
    """
    recipe = _fault_recipe(
        "an_fault_throw", {"fault_trace_anisotropy": 1.0, "fault_dip_anisotropy": 0.5}
    )
    model = model_from_recipe(GeologicalModel, recipe)
    box = model.bounding_box
    entries = model["fault"].builder.builders[0]._orthogonal_features
    anisotropy = []
    for name in ("fault_trace_anisotropy", "fault_dip_anisotropy"):
        feature, weight, _region, step, _b, _rule = entries.pop(name)
        direction = feature.evaluate_gradient(np.zeros((1, 3)))[0]
        anisotropy.append(
            {
                "name": name,
                "direction": direction,
                "weight": weight,
                "scale": float(np.min(box.step_vector) / 10),
                "step": step,
            }
        )
    return _plain({"recipe": recipe, **_fault_reference(model, "fault"), "anisotropy": anisotropy})


def build_updates_case() -> dict:
    """Make the references of the geometry updates (SC-004).

    The Python recipe has all derived geometry items as settings, the 2 new values and
    no anisotropy. Python does not add the data rows of an update one time, so the
    update recipe itself is no reference.

    Returns
    -------
    dict
        The ``updates``, the explicit ``recipe`` and the content of a fault file.
    """
    case = "ex_fault_4_minor_axis_3"
    builder = _load(case)["fault"].builder
    updates = [{"fault_minor_axis": 4.0}, {"fault_centre": [5.0, 5.0, 4.0]}]
    settings = {
        "fault_center": builder.fault_centre,
        "fault_normal_vector": builder.fault_normal_vector,
        "fault_slip_vector": builder.fault_slip_vector,
        "major_axis": builder.fault_major_axis,
        "minor_axis": builder.fault_minor_axis,
        "intermediate_axis": builder.fault_intermediate_axis,
        "fault_trace_anisotropy": 0.0,
        "fault_dip_anisotropy": 0.0,
    }
    settings = _plain(settings)
    settings["minor_axis"] = updates[0]["fault_minor_axis"]
    settings["fault_center"] = updates[1]["fault_centre"]
    return {"case": case, "updates": updates, **_inline_case(case, "fault", settings)}


def build_onlap_domain_case() -> dict:
    """Make the reference job of the domain fault of the model ``onlap_domain``.

    The model comes from ``tests/fault_evaluation/models.py``. It is not solved.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    path = ROOT / "tests" / "fault_evaluation" / "models.py"
    spec = importlib.util.spec_from_file_location("fault_evaluation_models", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return _reference(module.build_model("onlap_domain"), "domain_surface")


def build_extra(name: str) -> dict:
    """Make the content of one file of ``EXTRA_CASES``.

    Parameters
    ----------
    name : str
        A name of ``EXTRA_CASES``.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    if name == "an_fault_throw__strati_pli":
        return build_faulted_case("an_fault_throw", "strati", pli=True)
    if name == "ex_fault_3_drag_displacement__profile":
        return build_profile_case()
    if name == "an_fault_throw__anisotropy":
        return build_anisotropy_case()
    if name == "ex_fault_4_minor_axis_3__updates":
        return build_updates_case()
    if name == "inline_fault_points_pitch":
        settings = {"points": True, "fault_pitch": 60.0, "fault_slip_vector": None}
        return _inline_case("an_fault_throw", "fault", settings)
    if name == "onlap_domain__domain_surface":
        return build_onlap_domain_case()
    return _inline_case("an_fault_throw", "fault", {"force_mesh_geometry": True})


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
    if name in EXTRA_CASES:
        return build_extra(name)
    if "__" in name:
        case, feature = name.split("__")
        if feature in FAULT_CASES.get(case, ()):
            return build_fault_case(case, feature)
        if feature in FAULTED_CASES.get(case, ()):
            return build_faulted_case(case, feature)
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
