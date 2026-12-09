"""Write the reference jobs of the foliation build for the Rust tests.

For each case of ``CASES`` this script loads the recipe with Python, makes the
job of the foliation with ``make_job`` (no build before) and writes
``<case>.json`` in ``packages/loop_model_core/tests/data/instructions``.

For each foliation of ``CUT_CASES`` it writes ``<case>__<feature>.json``. This
file has the key ``cuts``: for each region of the foliation, in order, the
``source`` feature, the ``value`` and the side to ``keep`` (``above`` or
``below``). The script removes the regions before it makes the job.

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
NAMES = sorted(
    [*CASES, "rotated_box"]
    + [f"{case}__{feature}" for case, features in CUT_CASES.items() for feature in features]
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
    job = _job(model, feature)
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
        return build_cut_case(*name.split("__"))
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
