"""Write the Python references of the fold cases for the Rust tests (spec 025, plan D8).

For each case of ``CASES`` the script writes, in
``packages/loop_model_core/tests/data/folds/<case>/``:

- ``frames.fields.npz``: the Python-solved fold frames in the format of
  ``save_solved_fields`` (only the 3 coordinates of each frame, no folded foliation). The digest is
  the one of the version 3 recipe that the converter (``cargo run --example convert_recipe``)
  makes from the recipe of the case. This is the recipe that ``tests/common/v3.rs`` makes. If
  the file exists, the script loads it and does not solve.
- ``<feature>.json`` for each folded feature (a folded foliation, or a folded fold frame).
- ``recipe_supplied.yaml`` and ``data.csv``: the version 3 recipe with the Python profiles in
  ``limb_profile`` and ``axis_profile``, and its data.

The keys of a ``<feature>.json`` file are:

- ``feature``, ``frame`` (the name of its fold frame) and ``solve_order`` (the feature names in
  the Python build order).
- ``jobs``: the job of a folded foliation, or the 3 jobs of a folded fold frame. A job has the keys
  of ``make_instruction_fixtures.py`` (``feature`` is the name of the builder), ``settings``
  with ``rtol`` and ``atol`` of the solver, ``orthogonal`` (each entry with ``reference``,
  ``points``, ``weight`` and ``scale``) and ``fold``. A P2 job has ``cells`` = the nodes of its bucket grid, and ``buckets``, ``n_nodes`` and ``n_elements``. ``fold`` is the fold dict of ``_fold_dict``
  (``null`` if the job has no fold). The model index of the members of a frame is
  its place in the build order: the 3 members of each frame, and 1 for each other feature.
- ``fold_points`` and ``fold_vectors``: the raw rows of the fold data (the gradient rows, then
  the normal rows, as ``get_gradient_constraints`` and ``get_norm_constraints`` give them).
- ``axis``: ``{"given": [..]}`` (the ``fold_axis`` setting), ``{"mean_lineation": [..]}``
  (``av_fold_axis``) or ``{"rotation": {..}}`` (a fitted profile, the same as ``axis_profile``).
- ``limb`` and ``axis_profile`` (null if the axis is not a rotation): ``type``, ``params``,
  ``rotation_angle``, ``fold_frame_coordinate``, ``lags``, ``variogram``, ``npairs``,
  ``wavelengths`` (the result of ``find_wavelengths``), ``wavelength_guess`` (the first guess
  of the fit), ``fitted_angle`` (the profile at each data point) and ``converged``. A value is
  null if Python cannot compute it. The S-variogram keys are null if the setting
  ``*_calculate_wavelength`` is false.
- ``norm_target``: the target of the fold norm row (``resolve_fold_norm_target``).

The case ``faulted_fold`` (``tests/fault_evaluation/models.py``) is made in
``folds/faulted_fold/``. The script builds the model, writes its version 2 recipe, converts it
to ``recipe.yaml`` (version 3) and ``data.csv``, and loads the model again from the version 2
recipe. ``reference.npz`` holds ``points`` (the cell centres of a 20 x 20 x 10 grid in the box,
x slowest), ``values::folded_unit``, ``values::fold_frame__0``, ``ids``, and the
``rotation_angle`` and ``fitted_angle`` of the limb profile.

Run it from the repository root:
``python tests/native/make_fold_fixtures.py``
"""

from __future__ import annotations

import importlib.util
import json
import logging
import pathlib
import subprocess
import sys
import tempfile

import numpy as np
import yaml

_SCRIPT = pathlib.Path(__file__).resolve().parent / "make_instruction_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_instruction_fixtures", _SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
sys.modules.setdefault("make_instruction_fixtures", fixtures)
_spec.loader.exec_module(fixtures)

from LoopStructural.modelling.core import _native_build
from LoopStructural.modelling.core._recipe_io import (
    read_recipe_file,
    recipe_digest,
)
from LoopStructural.modelling.core._recipe_loader import model_from_recipe
from LoopStructural.modelling.core.geological_model import GeologicalModel
from LoopStructural.modelling.features.fold._svariogram import SVariogram

ROOT = fixtures.ROOT
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "folds"
CRATE = ROOT / "packages" / "loop_model_core"
#: The cases of the golden folder.
CASES = (
    "an_fold",
    "ex_fold_1_folded_foliation",
    "ex_fold_2_refolded_folds",
    "ex_fold_3_p2_fold",
)
#: The case with a fault and a fold, and the cells of its reference grid.
FAULTED = "faulted_fold"
LIMB_WAVELENGTH = 4500.0
REFERENCE_CELLS = (20, 20, 10)


def _convert(source: pathlib.Path, target: pathlib.Path) -> None:
    """Convert a version 2 recipe to version 3 with the converter of the crate.

    Parameters
    ----------
    source : pathlib.Path
        The version 2 recipe. The data files of its folder stay readable.
    target : pathlib.Path
        The version 3 recipe. The converter writes ``data.csv`` next to it.
    """
    target.parent.mkdir(parents=True, exist_ok=True)
    command = ["cargo", "run", "--quiet", "--example", "convert_recipe", "--", source, target]
    subprocess.run([str(part) for part in command], cwd=CRATE, check=True)


def _frames(model: GeologicalModel) -> list:
    """Return the fold frames of a model in build order.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    list
        The features that have a ``builders`` list of 3 members.
    """
    return [f for f in model.features if hasattr(getattr(f, "builder", None), "builders")]


def _members(model: GeologicalModel) -> dict:
    """Return the model index of each feature that the native build makes.

    The 3 members of a frame come one after the other. Each other feature has one index.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    dict
        ``id(feature)`` -> index. A frame itself has no entry, only its members.
    """
    found: dict = {}
    for feature in model.features:
        builders = getattr(getattr(feature, "builder", None), "builders", None)
        for member in [b.feature for b in builders] if builders else [feature]:
            found[id(member)] = len(found)
    return found


def _field_builders(model: GeologicalModel) -> dict:
    """Return the builders of the 3 coordinates of each fold frame.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    dict
        Name of the builder -> the builder.
    """
    return {b.name: b for frame in _frames(model) for b in frame.builder.builders}


def _write_fields(model: GeologicalModel, path: pathlib.Path, digest: str) -> None:
    """Write the solved fields of the frames of a model.

    Parameters
    ----------
    model : GeologicalModel
        The model with the frames solved.
    path : pathlib.Path
        The ``.fields.npz`` file.
    digest : str
        The digest of the version 3 recipe.
    """
    arrays: dict = {}
    fields: dict = {}
    for name, builder in _field_builders(model).items():
        arrays[name] = np.asarray(builder.interpolator.c, dtype=np.float64)
        fields[name] = {
            "support_type": type(builder.interpolator.support).__name__,
            **fixtures._structured_info(builder.interpolator.support, arrays[name]),
        }
    metadata = {
        "schema": "LoopStructural.SolvedFields",
        "version": 1,
        "recipe_sha256": digest,
        "fields": fields,
        "folds": {},
    }
    arrays["__metadata__"] = np.asarray(json.dumps(metadata))
    np.savez_compressed(path, **arrays)


def _read_fields(model: GeologicalModel, path: pathlib.Path, digest: str) -> None:
    """Set the solved fields of the frames of a model from a file.

    Parameters
    ----------
    model : GeologicalModel
        The model. Its frames are not solved.
    path : pathlib.Path
        The ``.fields.npz`` file.
    digest : str
        The digest of the version 3 recipe. A file with another digest is an error.
    """
    with np.load(path) as archive:
        metadata = json.loads(str(archive["__metadata__"]))
        if metadata["recipe_sha256"] != digest:
            raise ValueError(f"{path} is for another recipe; delete it and run again")
        for name, builder in _field_builders(model).items():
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


def _solved_model(case: str, path: pathlib.Path, digest: str) -> GeologicalModel:
    """Load the model of a case with its frames solved by Python.

    Parameters
    ----------
    case : str
        Name of the case folder.
    path : pathlib.Path
        The ``frames.fields.npz`` file. If it is missing, the script solves the frames and
        writes it.
    digest : str
        The digest of the version 3 recipe.

    Returns
    -------
    GeologicalModel
        The model. Only its frames are solved.
    """
    model = fixtures._load(case)
    model._native_build_enabled = False
    if path.exists():
        _read_fields(model, path, digest)
        return model
    for frame in _frames(model):
        frame.builder.update()
    _write_fields(model, path, digest)
    return model


def _fold_rows(builder: object) -> np.ndarray:
    """Return the raw fold rows of a folded builder.

    Parameters
    ----------
    builder : FoldedFeatureBuilder
        The builder.

    Returns
    -------
    numpy.ndarray
        The gradient rows, then the normal rows, columns ``x y z vx vy vz``.
    """
    rows = [builder.get_gradient_constraints()[:, :6], builder.get_norm_constraints()[:, :6]]
    return np.vstack([r for r in rows if r.shape[0] > 0]).copy()


def _guess(profile: object, wavelength: object, calculate: bool) -> object:
    """Return the first guess of the wavelength of a fit.

    Parameters
    ----------
    profile : BaseFoldRotationAngleProfile
        A new profile with the data.
    wavelength : float or None
        The wavelength of the settings.
    calculate : bool
        True if the fit finds the wavelength with the S-variogram.

    Returns
    -------
    float or None
        The wavelength of the guess. None if Python cannot make a guess.
    """
    try:
        guess = profile.initial_guess(wavelength=wavelength, calculate_wavelength=calculate)
    except (ValueError, IndexError, TypeError):
        return None
    return float(guess[3] if "w" in profile.params else guess[1])


def _profile_record(profile: object, wavelength: object, calculate: bool) -> dict:
    """Make the record of a fitted profile.

    Parameters
    ----------
    profile : BaseFoldRotationAngleProfile
        The profile that the builder fitted.
    wavelength : float or None
        The wavelength setting of the fit.
    calculate : bool
        The ``calculate_wavelength`` setting of the fit.

    Returns
    -------
    dict
        The record of the keys in the module docstring.
    """
    angle = np.asarray(profile.rotation_angle, dtype=float)
    coordinate = np.asarray(profile.fold_frame_coordinate, dtype=float)
    kind = type(profile)
    fresh = kind(angle, coordinate)
    guess = _guess(kind(angle, coordinate), wavelength, calculate)
    converged = bool(
        fresh.fit(params={"wavelength": wavelength, "calculate_wavelength": calculate})
    )
    # The fit is the one of the builder: a new profile gets the same parameters.
    assert all(
        np.isclose(profile.params[k], fresh.params[k], rtol=1e-9, atol=1e-12)
        for k in profile.params
    ), (profile.params, fresh.params)
    lags = variogram = npairs = wavelengths = None
    # Python makes the S-variogram only if the fit needs it (it can be very slow).
    if calculate:
        try:
            lags, variogram, npairs = SVariogram(coordinate, angle).calc_semivariogram()
            wavelengths = SVariogram(coordinate, angle).find_wavelengths()
        except (ValueError, IndexError):
            pass
    return {
        "type": _native_build._profile(profile)["type"],
        "params": {k: float(v) for k, v in profile.params.items()},
        "rotation_angle": angle,
        "fold_frame_coordinate": coordinate,
        "lags": lags,
        "variogram": variogram,
        "npairs": npairs,
        "wavelengths": wavelengths,
        "wavelength_guess": guess,
        "fitted_angle": np.asarray(profile(coordinate), dtype=float),
        "converged": converged,
    }


def _content(job: dict, name: str) -> dict:
    """Make the content of a job file. A P2 job has the grid of its search buckets as cells.

    Parameters
    ----------
    job : dict
        The job of ``_job``.
    name : str
        Name of the builder of the job.

    Returns
    -------
    dict
        The content of ``make_instruction_fixtures._content``. A P2 job also has the keys
        ``buckets`` (true), ``n_nodes`` and ``n_elements`` of its mesh.
    """
    mesh = job["mesh"]
    if mesh is None or "buckets" not in mesh["support"]["search"]:
        return fixtures._content(job, name)
    buckets = mesh["support"]["search"]["buckets"]
    cells = {
        "origin": buckets["origin"],
        "step_vector": buckets["step_vector"],
        "nsteps_cells": buckets["nsteps"],
    }
    support = {**mesh["support"], "search": {"cells": cells}}
    content = fixtures._content({**job, "mesh": {**mesh, "support": support}}, name)
    content["buckets"] = True
    content["n_nodes"] = len(mesh["support"]["nodes"])
    content["n_elements"] = len(mesh["support"]["elements"])
    return content


def _jobs(model: GeologicalModel, name: str, members: dict) -> list:
    """Make the jobs of a folded feature with the native job maker.

    Parameters
    ----------
    model : GeologicalModel
        The model. The frames that the feature needs are solved.
    name : str
        Name of the folded foliation or the folded fold frame.
    members : dict
        The result of ``_members``.

    Returns
    -------
    list of dict
        The job files: 1 for a foliation, 3 for a frame.
    """
    feature = model[name]
    builder = feature.builder
    known = _native_build._Index(None, None, members)
    saved: list = []
    try:
        if hasattr(builder, "builders"):
            pairs = [(b, b.feature, True) for b in builder.builders[:3]]
        else:
            pairs = [(builder, feature, False)]
        jobs = [
            (
                b,
                _native_build._job(
                    b,
                    owner,
                    None,
                    known,
                    {"feature": members[id(owner)]},
                    str(b.name),
                    True,
                    saved,
                    member,
                ),
            )
            for b, owner, member in pairs
        ]
    finally:
        _native_build._undo(saved)
    files = []
    for b, job in jobs:
        content = _content(job, job["name"])
        kwargs = b.build_arguments.get("solver_kwargs") or {}
        content["settings"].update({k: kwargs[k] for k in ("rtol", "atol") if k in kwargs})
        content["orthogonal"] = [
            {key: o[key] for key in ("reference", "points", "weight", "scale")}
            for o in job["orthogonal"]
        ]
        content["fold"] = None if job["mesh"] is None else job["mesh"]["fold"]
        files.append(fixtures._plain(content))
    return files


def _norm_target(builder: object, fold_dict: dict) -> float:
    """Return the target of the fold norm row of a folded builder.

    Parameters
    ----------
    builder : FoldedFeatureBuilder
        The builder, with its data restored.
    fold_dict : dict
        The fold dict of its job.

    Returns
    -------
    float
        The result of ``resolve_fold_norm_target`` with the settings of the job.
    """
    from loop_interpolation._fold_norm_alignment import resolve_fold_norm_target
    from loop_interpolation._fold_setup import world_norm_constraints

    weights = fold_dict["weights"]
    return float(
        resolve_fold_norm_target(
            fold=builder.fold,
            normal_constraints=world_norm_constraints(builder.interpolator),
            fold_norm=weights.get("norm", weights.get("fold_norm", -1.0)),
            dgz_alignment=weights.get("alignment", weights.get("dgz_alignment", "warn")),
            logger=logging.getLogger("make_fold_fixtures"),
        )
    )


def _folded_names(model: GeologicalModel) -> list:
    """Return the names of the folded features of a model.

    Parameters
    ----------
    model : GeologicalModel
        The model.

    Returns
    -------
    list of str
        The folded foliations and the folded fold frames.
    """
    names = []
    for feature in model.features:
        builder = getattr(feature, "builder", None)
        first = builder.builders[0] if hasattr(builder, "builders") else builder
        if getattr(first, "fold", None) is not None:
            names.append(feature.name)
    return names


def _feature_file(model: GeologicalModel, name: str, members: dict) -> tuple:
    """Make the file of one folded feature.

    Parameters
    ----------
    model : GeologicalModel
        The model with its frames solved.
    name : str
        Name of the folded feature.
    members : dict
        The result of ``_members``.

    Returns
    -------
    tuple
        The content of the JSON file, the limb profile and the axis profile of the fold (the
        axis profile is None for a constant axis).
    """
    feature = model[name]
    builder = (
        feature.builder.builders[0] if hasattr(feature.builder, "builders") else feature.builder
    )
    rows = _fold_rows(builder)
    jobs = _jobs(model, name, members)
    fold = builder.fold
    arguments = builder.build_arguments
    limb = _profile_record(
        fold.fold_limb_rotation,
        arguments.get("limb_wl"),
        arguments.get("limb_calculate_wavelength", True),
    )
    axis_profile = None
    if fold.fold_axis_rotation is not None:
        axis_profile = _profile_record(
            fold.fold_axis_rotation,
            arguments.get("axis_wl"),
            arguments.get("axis_calculate_wavelength", True),
        )
    if axis_profile is not None:
        axis = {"rotation": axis_profile}
    elif "av_fold_axis" in arguments:
        axis = {"mean_lineation": np.asarray(fold.fold_axis, dtype=float)}
    else:
        axis = {"given": np.asarray(fold.fold_axis, dtype=float)}
    content = {
        "feature": name,
        "frame": fold.foldframe.name,
        "solve_order": [f.name for f in model.features],
        "jobs": jobs,
        "fold_points": rows[:, :3],
        "fold_vectors": rows[:, 3:],
        "axis": axis,
        "limb": limb,
        "axis_profile": axis_profile,
        "norm_target": _norm_target(builder, jobs[0]["fold"]),
    }
    return fixtures._plain(content), fold.fold_limb_rotation, fold.fold_axis_rotation


def _supplied(recipe: dict, profiles: dict) -> dict:
    """Put the Python profiles in the version 3 recipe.

    Parameters
    ----------
    recipe : dict
        The version 3 recipe.
    profiles : dict
        Name of a folded feature -> (limb profile, axis profile or None).

    Returns
    -------
    dict
        The recipe with ``limb_profile`` and ``axis_profile`` in the settings of the features.
    """
    for item in recipe["model"]["features"]:
        if item["name"] in profiles:
            limb, axis = profiles[item["name"]]
            item["settings"]["limb_profile"] = _native_build._profile(limb)
            if axis is not None:
                item["settings"]["axis_profile"] = _native_build._profile(axis)
    return recipe


def build_case(case: str, out: pathlib.Path = OUT) -> None:
    """Write the files of one case of the golden folder.

    Parameters
    ----------
    case : str
        A name of ``CASES``.
    out : pathlib.Path, optional
        Output folder.
    """
    folder = out / case
    folder.mkdir(parents=True, exist_ok=True)
    _convert(fixtures.CASE_FOLDER / case / "recipe.yaml", folder / "recipe_supplied.yaml")
    plain = read_recipe_file(folder / "recipe_supplied.yaml")
    model = _solved_model(case, folder / "frames.fields.npz", recipe_digest(plain))
    members = _members(model)
    profiles = {}
    for name in _folded_names(model):
        content, limb, axis = _feature_file(model, name, members)
        profiles[name] = (limb, axis)
        path = folder / f"{name}.json"
        path.write_text(json.dumps(content, allow_nan=False, separators=(",", ":")) + "\n")
        print(f"wrote {path}")
    text = yaml.safe_dump(_supplied(plain, profiles), sort_keys=False)
    (folder / "recipe_supplied.yaml").write_text(text)
    print(f"wrote {folder / 'recipe_supplied.yaml'}")


def _faulted_module() -> object:
    """Load ``tests/fault_evaluation/models.py``.

    Returns
    -------
    module
        The module that makes the model ``faulted_fold``.
    """
    path = ROOT / "tests" / "fault_evaluation" / "models.py"
    spec = importlib.util.spec_from_file_location("fault_evaluation_models", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build_faulted(out: pathlib.Path = OUT) -> None:
    """Write the files of the case ``faulted_fold``.

    Parameters
    ----------
    out : pathlib.Path, optional
        Output folder.
    """
    folder = out / FAULTED
    folder.mkdir(parents=True, exist_ok=True)
    built = _faulted_module()._build_recipe(FAULTED, solve=True)
    with tempfile.TemporaryDirectory() as temp:
        v2 = pathlib.Path(temp) / "recipe.yaml"
        built.save_recipe(v2)
        # The v3 fixture changes the limb wavelength of the fault evaluation model on
        # purpose. The value limb_wl 1.0 aliases on a fold frame coordinate of +-4500:
        # the Fourier fit then has many equal optima. The S-variogram guess is too slow
        # on this data (about 4e9 lag steps). Use a fixed wavelength of half the range.
        text = v2.read_text()
        assert text.count("limb_wl: 1.0") == 1
        text = text.replace("limb_wl: 1.0", f"limb_wl: {LIMB_WAVELENGTH}")
        v2.write_text(text)
        _convert(v2, folder / "recipe.yaml")
        # The Rust code builds from the recipe: the numbers come from the model that it gives.
        model = model_from_recipe(GeologicalModel, read_recipe_file(v2), base_path=v2.parent)
        model.update()
    box = model.bounding_box
    axes = [
        box.origin[i] + (np.arange(n) + 0.5) * (box.maximum[i] - box.origin[i]) / n
        for i, n in enumerate(REFERENCE_CELLS)
    ]
    points = np.stack([g.ravel() for g in np.meshgrid(*axes, indexing="ij")], axis=1)
    limb = model["folded_unit"].builder.fold.fold_limb_rotation
    coordinate = np.asarray(limb.fold_frame_coordinate, dtype=float)
    print("limb fit c0 c1 c2 w:", limb._c0, limb._c1, limb._c2, limb._w)
    np.savez_compressed(
        folder / "reference.npz",
        points=points,
        ids=np.asarray(model.evaluate_model(points), dtype=float),
        rotation_angle=np.asarray(limb.rotation_angle, dtype=float),
        fitted_angle=np.asarray(limb(coordinate), dtype=float),
        **{
            "values::folded_unit": np.asarray(
                model.evaluate_feature_value("folded_unit", points), dtype=float
            ),
            "values::fold_frame__0": np.asarray(model["fold_frame"][0].evaluate_value(points)),
        },
    )
    print(f"wrote {folder / 'reference.npz'}")


def main(out: pathlib.Path = OUT) -> int:
    """Write the files of the fold cases.

    Parameters
    ----------
    out : pathlib.Path, optional
        Output folder.

    Returns
    -------
    int
        0 when the files are written.
    """
    for case in CASES:
        build_case(case, out)
    build_faulted(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
