"""Write the Python instruction references of the faulted fault cases for the Rust tests.

A faulted fault is a fault that has other faults in its ``faults`` list: the younger
faults displace it. This script builds two cases with the Python path (no native build)
and writes, in ``packages/loop_model_core/tests/data/faulted_faults/<case>/``:

- ``recipe.yaml``: the version 2 recipe of the built model (``model.save_recipe``, inline
  data). The folder also holds ``recipe.v3.yaml``. It is not written here: the task that
  makes the fixtures runs ``cargo run --release --example convert_recipe`` once.
- ``<fault>.json`` for each faulted fault.
- ``zero_b/<fault>.json`` for ``an_crossing_faults``: the same file for a copy where
  ``fault_b`` has displacement 0.

The cases are:

- ``cutting_faults``: the model ``cutting_faults`` of ``tests/fault_evaluation/models.py``.
  The faulted fault is ``fault_1`` (``faults=[fault_0]``).
- ``an_crossing_faults``: a box from 0 to 1000 with 10000 elements. ``fault_b`` is
  vertical (strike east-west, normal [0, 1, 0], slip [0, 0, 1], displacement 30).
  ``fault_a`` (``faults=[fault_b]``) strikes north-south, dips 60 degrees to the east
  and has displacement 50. The foliation ``strati`` has flat layers with values 300, 500
  and 700. Each point of ``strati`` is moved by the throw of its block: the sum of the slip
  of each fault whose hanging wall holds the point (the side of the normal).

The keys of a ``<fault>.json`` file are:

- ``feature``, ``geometry`` (as the fault files of spec 019) and ``jobs_from``
  (``native`` for rows from ``_native_build.make_fault_jobs``, ``builder`` for rows from
  the data of the builders).
- ``support`` and ``support_unfaulted``: ``origin``, ``step`` and ``nsteps`` of the grid of
  the first job. ``support_unfaulted`` is the same for the same model with an empty
  ``faults`` list for this fault (OP1).
- ``jobs``: the 3 jobs. Each job has ``coordinate``, ``data`` (the raw rows, local frame, as
  tables with ``cols`` and row-major ``values``), ``orthogonal`` (the orthogonality
  entries: ``reference``, ``points``, ``weight`` and ``scale``), ``faults`` and
  ``vector_faults`` (the model indices of the faults of the job).
- ``order``: the names of ``cutters_first(with_cutters(builder.faults))``.
- ``restored``: the 3 tables of each coordinate after ``add_data_to_interpolator`` (local
  frame): ``value``, ``gradient``, ``normal`` and ``tangent``.

Each case folder also holds two ``.npz`` files. They come from the model that the version 2
recipe gives (``reload_model``), solved once:

- ``faults.fields.npz``: the solved fields of the displacing faults (``DISPLACING``) in the
  format of ``save_solved_fields``: ``<fault>__0``, ``<fault>__1`` and ``<fault>__2``. The
  digest is the one of ``recipe.v3.yaml``. It has no field of a faulted fault.
- ``reference.npz``: ``model_points`` (the cell centres of a (20, 20, 10) grid in the model
  box, x slowest), ``ids`` (``model.evaluate_model``) and ``displacement::<fault>``
  (``model[fault].evaluate_displacement``, model units) for each fault of ``DISPLACING`` and
  ``CASES``.

The script writes nothing for a file that exists, unless you give ``--force``.

Run it from the repository root:
``python tests/native/make_faulted_fault_fixtures.py [--force]``
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import math
import pathlib
import sys
import tempfile

import numpy as np
import pandas as pd

from LoopStructural.modelling.core import _native_build
from LoopStructural.modelling.core._recipe_io import read_recipe_file, recipe_digest
from LoopStructural.modelling.core._recipe_loader import model_from_recipe
from LoopStructural.modelling.core.geological_model import GeologicalModel
from LoopStructural.utils._fault_block import cutters_first, with_cutters

_SCRIPT = pathlib.Path(__file__).resolve().parent / "make_instruction_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_instruction_fixtures", _SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
sys.modules.setdefault("make_instruction_fixtures", fixtures)
_spec.loader.exec_module(fixtures)

ROOT = fixtures.ROOT
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "faulted_faults"
#: Name of the case -> names of its faulted faults.
CASES = {
    "cutting_faults": ["fault_1"],
    "an_crossing_faults": ["fault_a"],
}
#: Name of the case -> names of its displacing faults (the faults with no ``faults`` list).
DISPLACING = {
    "cutting_faults": ["fault_0"],
    "an_crossing_faults": ["fault_b"],
}
#: The grid of the reference points: the cells in x, y and z.
REFERENCE_CELLS = (20, 20, 10)
#: The case that also has the folder ``zero_b``, and the fault of that folder.
ZERO_CASE = "an_crossing_faults"
ZERO_FOLDER = "zero_b"
#: Keys of the file of a faulted fault.
KEYS = {
    "feature",
    "geometry",
    "jobs_from",
    "support",
    "support_unfaulted",
    "jobs",
    "order",
    "restored",
}
#: The families of the restored tables.
RESTORED = ("value", "gradient", "normal", "tangent")
_SIN60, _COS60 = math.sin(math.radians(60.0)), math.cos(math.radians(60.0))
#: Fault geometry of ``an_crossing_faults``.
_CENTRE = np.array([500.0, 500.0, 500.0])
#: Centre of ``fault_a``: on its own plane, 100 units off the plane of ``fault_b``, so no
#: constraint row of ``fault_a`` lies on the surface of ``fault_b`` (restore side is stable).
_CENTRE_A = np.array([500.0, 400.0, 500.0])
_NORMAL_A = np.array([_SIN60, 0.0, _COS60])
_SLIP_A = np.array([_COS60, 0.0, -_SIN60])
_NORMAL_B = np.array([0.0, 1.0, 0.0])
_SLIP_B = np.array([0.0, 0.0, 1.0])
_AXES = {"major_axis": 2000.0, "minor_axis": 1000.0, "intermediate_axis": 2000.0}
_STRATI_VALUES = (300.0, 500.0, 700.0)
_STRATI_XY = (100.0, 300.0, 700.0, 900.0)


def _rows(points: np.ndarray, name: str, value: float | None = None, normal=None) -> list:
    """Make the data rows of one feature.

    Parameters
    ----------
    points : numpy.ndarray
        The points, shape (n, 3).
    name : str
        Name of the feature.
    value : float, optional
        Value of the points. If None, the rows have a normal.
    normal : sequence of float, optional
        Normal of the rows. It is used when ``value`` is None.

    Returns
    -------
    list of dict
        The rows.
    """
    rows = []
    for x, y, z in np.asarray(points, dtype=float).reshape(-1, 3):
        row = {"X": x, "Y": y, "Z": z, "feature_name": name}
        if value is None:
            row.update(nx=normal[0], ny=normal[1], nz=normal[2])
        else:
            row["val"] = value
        rows.append(row)
    return rows


def _throw(point: np.ndarray, disp_b: float) -> float:
    """Return the vertical throw of the block of a point of ``an_crossing_faults``.

    The throw is the sum of the z part of the slip of each fault whose hanging wall holds
    the point. The hanging wall of a fault is the side of its normal.

    Parameters
    ----------
    point : numpy.ndarray
        The point.
    disp_b : float
        Displacement of ``fault_b``.

    Returns
    -------
    float
        The throw in z.
    """
    throw = 0.0
    if _NORMAL_B @ (point - _CENTRE) > 0:
        throw += disp_b * _SLIP_B[2]
    if _NORMAL_A @ (point - _CENTRE) > 0:
        throw += 50.0 * _SLIP_A[2]
    return throw


def _crossing_data(disp_b: float) -> pd.DataFrame:
    """Make the data of ``an_crossing_faults``.

    Parameters
    ----------
    disp_b : float
        Displacement of ``fault_b``.

    Returns
    -------
    pandas.DataFrame
        The rows of ``fault_b``, ``fault_a`` and ``strati``.
    """
    rows = _rows(np.array([[x, 500.0, 500.0] for x in (200.0, 500.0, 800.0)]), "fault_b", 0.0)
    rows += _rows(_CENTRE, "fault_b", None, _NORMAL_B)
    points = []
    for y in (200.0, 350.0, 650.0, 800.0):
        # The data of the older fault are moved by the younger fault, then put on its plane.
        z = 500.0 + (disp_b * _SLIP_B[2] if y > 500.0 else 0.0)
        points.append([500.0 - (_COS60 / _SIN60) * (z - 500.0), y, z])
    rows += _rows(np.array(points), "fault_a", 0.0)
    rows += _rows(_CENTRE_A, "fault_a", None, _NORMAL_A)
    for value in _STRATI_VALUES:
        for x in _STRATI_XY:
            for y in _STRATI_XY:
                point = np.array([x, y, value])
                point[2] += _throw(point, disp_b)
                rows += _rows(point, "strati", value)
    return pd.DataFrame(rows)


def build_crossing_model(disp_b: float = 30.0) -> GeologicalModel:
    """Build ``an_crossing_faults`` with the Python path and solve it.

    Parameters
    ----------
    disp_b : float, optional
        Displacement of ``fault_b``. The default is 30.

    Returns
    -------
    GeologicalModel
        The solved model.
    """
    model = GeologicalModel(np.zeros(3), np.full(3, 1000.0))
    model.data = _crossing_data(disp_b)
    common = {"nelements": 10000, **_AXES}
    model.create_and_add_fault(
        "fault_b",
        disp_b,
        fault_normal_vector=_NORMAL_B,
        fault_slip_vector=_SLIP_B,
        fault_center=_CENTRE,
        **common,
    )
    model.create_and_add_fault(
        "fault_a",
        50.0,
        fault_normal_vector=_NORMAL_A,
        fault_slip_vector=_SLIP_A,
        faults=[model["fault_b"]],
        fault_center=_CENTRE_A,
        **common,
    )
    model.create_and_add_foliation("strati", nelements=10000)
    column = model.stratigraphic_column
    column.clear(basement=False)
    for i, thickness in enumerate((300.0, 200.0, 200.0, np.inf)):
        column.add_unit(f"unit_{i}", thickness=thickness, id=i)
    column.group_mapping["Group_0"] = "strati"
    model.update()
    return model


def build_cutting_model() -> GeologicalModel:
    """Build ``cutting_faults`` of ``tests/fault_evaluation/models.py`` and solve it.

    Returns
    -------
    GeologicalModel
        The solved model.
    """
    sys.path.insert(0, str(ROOT / "tests"))
    from fault_evaluation.models import build_model

    model = build_model("cutting_faults")
    model.update()
    return model


def build_case_model(case: str, disp_b: float = 30.0) -> GeologicalModel:
    """Build the model of a case with the Python path and solve it.

    Parameters
    ----------
    case : str
        A name of ``CASES``.
    disp_b : float, optional
        Displacement of ``fault_b`` (``an_crossing_faults`` only). The default is 30.

    Returns
    -------
    GeologicalModel
        The solved model.
    """
    if case == "cutting_faults":
        return build_cutting_model()
    return build_crossing_model(disp_b)


def reload_model(model: GeologicalModel, unfault: str | None = None) -> GeologicalModel:
    """Load a model again from its version 2 recipe.

    The Rust code builds from the recipe, so the numbers of the files come from the model
    that the recipe gives. The model is not solved.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    unfault : str, optional
        Name of a fault. If given, the function empties the ``faults`` list of this fault
        before it loads the model. The default is None.

    Returns
    -------
    GeologicalModel
        The new model.
    """
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "recipe.yaml"
        model.save_recipe(path)
        recipe = read_recipe_file(path)
        for item in recipe["model"]["features"]:
            if item["kind"] == "fault" and item["name"] == unfault:
                item["faults"] = []
        loaded = model_from_recipe(GeologicalModel, recipe, base_path=pathlib.Path(folder))
    _scale_fallback_normals(loaded)
    return loaded


def _scale_fallback_normals(model: GeologicalModel) -> None:
    """Scale the fallback coordinate 0 normal row of each fault with no ``nx`` data by 4.

    Spec 019 FR-002 difference 2 (the native-job convention): the engine writes this row
    with length 2/minor, and Python writes 0.5/minor. The rows of the builders are scaled
    by 4 before the jobs, the restored rows and the solves, so all Python outputs use the
    row of the engine. ``make_instruction_fixtures.py`` does the same.

    Parameters
    ----------
    model : GeologicalModel
        A model that is not solved. Its fault builders are changed in place.
    """
    names = {n for group in (CASES, DISPLACING) for faults in group.values() for n in faults}
    for name in names & set(model.feature_name_index):
        raw = model.data[model.data["feature_name"] == name]
        if "nx" in raw and raw["nx"].notna().any():
            continue
        table = model[name].builder.builders[0].data
        table[["nx", "ny", "nz"]] = table[["nx", "ny", "nz"]] * 4


def _table(table: np.ndarray, cols: int) -> dict:
    """Return a data table as ``cols`` and row-major ``values``.

    Parameters
    ----------
    table : numpy.ndarray
        The table. It can have no row.
    cols : int
        The column count.

    Returns
    -------
    dict
        The column count and the values.
    """
    return {"cols": cols, "values": np.asarray(table, dtype=float).reshape(-1, cols).ravel()}


def _pending(model: GeologicalModel, fault: str) -> dict:
    """Return the faults that a build of ``fault`` needs, with their model indices.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    fault : str
        Name of the fault.

    Returns
    -------
    dict
        ``id(fault) -> (fault, index)`` for the fault and the faults that cut it.
    """
    found = with_cutters([model[fault]])
    return {id(f): (f, model.feature_name_index[f.name]) for f in found}


def _grid(job: dict) -> dict:
    """Return ``origin``, ``step`` and ``nsteps`` of the grid of a job.

    Parameters
    ----------
    job : dict
        A job of ``make_fault_jobs``.

    Returns
    -------
    dict
        The grid numbers.
    """
    grid = job["grid"]
    return {"origin": grid["origin"], "step": grid["step_vector"], "nsteps": grid["nsteps"]}


def _jobs(model: GeologicalModel, fault: str) -> tuple:
    """Make the 3 raw jobs of a fault.

    Parameters
    ----------
    model : GeologicalModel
        The model.
    fault : str
        Name of the fault.

    Returns
    -------
    tuple
        The support, the jobs and ``"native"`` or ``"builder"`` (where the rows come from).
    """
    feature = model[fault]
    builder = feature.builder
    index = model.feature_name_index[fault]
    try:
        _shell, made = _native_build.make_fault_jobs(feature, None, index, _pending(model, fault))
    except _native_build._NotNative:
        interpolator = builder.builders[0].interpolator
        support = interpolator.support
        grid = {
            "origin": support.origin,
            "step": support.step_vector,
            "nsteps": support.nsteps,
        }
        jobs = []
        for c in range(3):
            data = builder.builders[c].data
            families = {
                "value": (["X", "Y", "Z", "val", "w"], data["val"].notna()),
                "gradient": (["X", "Y", "Z", "gx", "gy", "gz", "w"], data["gx"].notna()),
                "normal": (["X", "Y", "Z", "nx", "ny", "nz", "w"], data["nx"].notna()),
                "tangent": (["X", "Y", "Z", "tx", "ty", "tz", "w"], data["tx"].notna()),
            }
            jobs.append(
                {
                    "coordinate": c,
                    "data": {
                        key: _table(data.loc[mask, cols].to_numpy(float), len(cols))
                        for key, (cols, mask) in families.items()
                    },
                    "orthogonal": [],
                    "faults": [],
                    "vector_faults": [],
                }
            )
        return grid, jobs, "builder"
    jobs = [
        {
            "coordinate": c,
            "data": fixtures._tables(job),
            "orthogonal": [
                {
                    "reference": o["reference"],
                    "points": o["points"],
                    "weight": o["weight"],
                    "scale": o["scale"],
                }
                for o in job["orthogonal"]
            ],
            "faults": job["faults"],
            "vector_faults": job["vector_faults"],
        }
        for c, job in enumerate(made)
    ]
    return _grid(made[0]), jobs, "native"


def _restored(model: GeologicalModel, fault: str) -> list:
    """Return the tables of the 3 coordinates after ``add_data_to_interpolator``.

    Parameters
    ----------
    model : GeologicalModel
        The model. The fault is built. Its builders then hold the restored rows only until
        the next solve.
    fault : str
        Name of the fault.

    Returns
    -------
    list of dict
        One dict of tables for each coordinate. The rows are in the local frame.
    """
    result = []
    for builder in model[fault].builder.builders:
        builder.data_added = False
        builder.add_data_to_interpolator()
        interpolator = builder.interpolator
        result.append(
            {
                "value": _table(interpolator.get_value_constraints(), 5),
                "gradient": _table(interpolator.get_gradient_constraints(), 7),
                "normal": _table(interpolator.get_norm_constraints(), 7),
                "tangent": _table(interpolator.get_tangent_constraints(), 7),
            }
        )
    return result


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


def build_fault_file(model: GeologicalModel, fault: str) -> dict:
    """Make the content of the file of one faulted fault.

    Parameters
    ----------
    model : GeologicalModel
        The solved model.
    fault : str
        Name of the faulted fault.

    Returns
    -------
    dict
        The content of the JSON file.
    """
    # The file holds the model that the recipe gives (see ``reload_model``).
    other = reload_model(model, fault)
    support_unfaulted, _jobs_unfaulted, _from = _jobs(other, fault)
    model = reload_model(model)
    model.update()
    builder = model[fault].builder
    support, jobs, jobs_from = _jobs(model, fault)
    order = [f.name for f in cutters_first(with_cutters(builder.builders[0].faults))]
    return fixtures._plain(
        {
            "feature": fault,
            "geometry": _geometry(builder),
            "jobs_from": jobs_from,
            "support": support,
            "support_unfaulted": support_unfaulted,
            "jobs": jobs,
            "order": order,
            "restored": _restored(model, fault),
        }
    )


def _write_json(path: pathlib.Path, content: dict, force: bool) -> bool:
    """Write a JSON file if it is missing or ``force`` is true.

    Parameters
    ----------
    path : pathlib.Path
        The file.
    content : dict
        The content.
    force : bool
        If true, write a file that exists.

    Returns
    -------
    bool
        True if the function wrote the file.
    """
    if path.exists() and not force:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(content, allow_nan=False, separators=(",", ":")) + "\n")
    print(f"wrote {path}")
    return True


def _run_case(case: str, out: pathlib.Path, force: bool) -> None:
    """Write the files of one case.

    Parameters
    ----------
    case : str
        A name of ``CASES``.
    out : pathlib.Path
        Output folder.
    force : bool
        If true, write the files that exist.
    """
    folder = out / case
    wanted = [folder / "recipe.yaml"] + [folder / f"{f}.json" for f in CASES[case]]
    if case == ZERO_CASE:
        wanted += [folder / ZERO_FOLDER / f"{f}.json" for f in CASES[case]]
    if not force and all(path.exists() for path in wanted):
        return
    model = build_case_model(case)
    folder.mkdir(parents=True, exist_ok=True)
    if force or not (folder / "recipe.yaml").exists():
        model.save_recipe(folder / "recipe.yaml")
        print(f"wrote {folder / 'recipe.yaml'}")
    for fault in CASES[case]:
        if force or not (folder / f"{fault}.json").exists():
            _write_json(folder / f"{fault}.json", build_fault_file(model, fault), True)
    if case == ZERO_CASE:
        zero = build_case_model(case, 0.0)
        for fault in CASES[case]:
            path = folder / ZERO_FOLDER / f"{fault}.json"
            if force or not path.exists():
                _write_json(path, build_fault_file(zero, fault), True)


def reference_points(model: GeologicalModel) -> np.ndarray:
    """Return the cell centres of the reference grid in the model box.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    numpy.ndarray
        The points, shape (4000, 3), with x slowest and z fastest.
    """
    box = model.bounding_box
    axes = [
        box.origin[i] + (np.arange(n) + 0.5) * (box.maximum[i] - box.origin[i]) / n
        for i, n in enumerate(REFERENCE_CELLS)
    ]
    grid = np.meshgrid(*axes, indexing="ij")
    return np.stack([g.ravel() for g in grid], axis=1)


def build_fields_file(model: GeologicalModel, case: str, path: pathlib.Path) -> None:
    """Write the solved fields of the displacing faults of a case.

    Parameters
    ----------
    model : GeologicalModel
        The model that the recipe gives, solved.
    case : str
        A name of ``CASES``.
    path : pathlib.Path
        The ``faults.fields.npz`` file. The digest is the one of ``recipe.v3.yaml`` in the
        folder of the case.
    """
    arrays: dict = {}
    fields: dict = {}
    for name, builder in fixtures._field_builders(model, DISPLACING[case]).items():
        arrays[name] = np.asarray(builder.interpolator.c, dtype=np.float64)
        fields[name] = {
            "support_type": type(builder.interpolator.support).__name__,
            **fixtures._structured_info(builder.interpolator.support, arrays[name]),
        }
    recipe = read_recipe_file(path.parent / "recipe.v3.yaml")
    metadata = {
        "schema": "LoopStructural.SolvedFields",
        "version": 1,
        "recipe_sha256": recipe_digest(recipe),
        "fields": fields,
        "folds": {},
    }
    arrays["__metadata__"] = np.asarray(json.dumps(metadata))
    np.savez_compressed(path, **arrays)


def build_reference(model: GeologicalModel, case: str, path: pathlib.Path) -> None:
    """Write the Python ids and displacements of a case at the reference points.

    Parameters
    ----------
    model : GeologicalModel
        The model that the recipe gives, solved.
    case : str
        A name of ``CASES``.
    path : pathlib.Path
        The ``reference.npz`` file.
    """
    points = reference_points(model)
    arrays = {"model_points": points, "ids": np.asarray(model.evaluate_model(points), float)}
    for fault in DISPLACING[case] + CASES[case]:
        arrays[f"displacement::{fault}"] = np.asarray(
            model[fault].evaluate_displacement(points), dtype=float
        )
    np.savez_compressed(path, **arrays)


def _run_fields(case: str, out: pathlib.Path, force: bool) -> None:
    """Write ``faults.fields.npz`` and ``reference.npz`` of one case.

    Parameters
    ----------
    case : str
        A name of ``CASES``.
    out : pathlib.Path
        Output folder.
    force : bool
        If true, write the files that exist.
    """
    folder = out / case
    fields, reference = folder / "faults.fields.npz", folder / "reference.npz"
    if not force and fields.exists() and reference.exists():
        return
    model = reload_model(build_case_model(case))
    model.update()
    if force or not fields.exists():
        build_fields_file(model, case, fields)
        print(f"wrote {fields}")
    if force or not reference.exists():
        build_reference(model, case, reference)
        print(f"wrote {reference}")


def main(out: pathlib.Path = OUT, force: bool = False) -> int:
    """Write the files of the faulted fault cases.

    Parameters
    ----------
    out : pathlib.Path, optional
        Output folder.
    force : bool, optional
        If true, write the files that exist.

    Returns
    -------
    int
        0 when the files are written.
    """
    for case in CASES:
        _run_case(case, out, force)
        _run_fields(case, out, force)
    return 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--force", action="store_true", help="write the files that exist")
    sys.exit(main(force=parser.parse_args().force))
