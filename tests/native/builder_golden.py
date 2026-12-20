"""Compare an engine model with the golden reference of a case (spec 031, D14)."""

from __future__ import annotations

import warnings
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import yaml
from loop_model_core import Model, UnknownFeatureError

from tests.model_golden import measures

CASES_DIR: Path = Path(__file__).resolve().parents[1] / "model_golden" / "cases"


class _EngineFeature:
    """Give one feature of an engine model the interface of ``measures._distance``."""

    def __init__(self, model: Model, name: str) -> None:
        self._model = model
        self._name = name

    def evaluate_value(self, xyz: np.ndarray) -> np.ndarray:
        """Return the values of the feature at the points."""
        return self._model.evaluate(self._name, xyz)

    def evaluate_gradient(self, xyz: np.ndarray) -> np.ndarray:
        """Return the gradients of the feature at the points."""
        return self._model.gradients(self._name, xyz)


def compare_to_reference(model: Model, case_id: str, *, ids: bool = True) -> list[str]:
    """Compare an engine model with the reference of a golden case.

    The function uses the ``re-solve`` tolerances. It checks the model ids on the
    grid, the distance of the reference surface vertices to the level of the
    feature, and the fault displacement.

    The reference ids use -1 for "no unit" (Python). As in the Rust golden tests
    (``golden_fold.rs`` ``reference_ids``, ``golden_surfaces.rs``), a reference
    -1 cell agrees when the engine id is the basement id (the id of the basement
    event in ``model.history``; 0 if there is none) or the id of the last unit
    of the youngest group (a reference -1 above the top boundary). A reference id
    that is not a unit id of the history, not the basement id and not -1 is not
    compared.

    A surface of a feature that the engine does not know is skipped. The function
    gives a ``UserWarning`` that names each skipped surface.

    Parameters
    ----------
    model : loop_model_core.Model
        The model. The caller must have called ``update()``.
    case_id : str
        The case folder name in ``tests/model_golden/cases``.
    ids : bool, default True
        If False, do not check the model ids.

    Returns
    -------
    list of str
        One text for each failed measure. An empty list means that all pass.
    """
    case = CASES_DIR / case_id
    box = yaml.safe_load((case / "recipe.yaml").read_text(encoding="utf-8"))["model"][
        "bounding_box"
    ]
    origin = np.asarray(box["origin"], dtype=float)
    maximum = np.asarray(box["maximum"], dtype=float)
    size = float(np.max(maximum - origin))
    tol = measures.TIERS["re-solve"]
    shape = SimpleNamespace(bounding_box=SimpleNamespace(origin=origin, maximum=maximum))
    failures: list[str] = []
    skipped: list[str] = []

    with np.load(case / "reference.npz", allow_pickle=False) as reference:
        if ids:
            xyz = measures.cell_centres(shape, measures.GRID_CELLS)
            got = np.asarray(model.unit_ids(xyz)).reshape(measures.GRID_CELLS)
            want = np.asarray(reference["ids"])
            events = list(model.history)
            units = [e["id"] for e in events if e.get("kind") == "unit" and "id" in e]
            basement = next(
                (e["id"] for e in events if e.get("kind") == "basement" and "id" in e), 0
            )
            top = units[-1] if units else basement
            comparable = (want == -1) | np.isin(want, units + [basement])
            agree = np.where(want == -1, (got == basement) | (got == top), got == want)
            disagreement = float(np.mean(~agree[comparable]))
            if disagreement > tol.id_disagreement:
                failures.append(
                    f"model ids: disagreement {disagreement:.5f} > {tol.id_disagreement}"
                )
        for key in reference.files:
            prefix, _, rest = key.partition("::")
            if prefix == "surface":
                name, _, text = rest.rpartition("@")
                try:
                    distance = measures._distance(
                        _EngineFeature(model, name), reference[key], float(text)
                    )
                except UnknownFeatureError:
                    skipped.append(key)
                    continue
                if distance > tol.position_rel * size:
                    failures.append(
                        f"surface {rest}: distance {distance:.6g} > {tol.position_rel * size:.6g}"
                    )
            elif prefix == "displacement":
                points = measures.cell_centres(shape, measures.DISPLACEMENT_CELLS)
                got = np.asarray(model.displacement(points, fault=rest), dtype=float)
                difference = float(np.max(np.abs(got - reference[key])))
                if not difference <= tol.displacement_rel * size:
                    failures.append(
                        f"displacement {rest}: difference {difference:.6g}"
                        f" > {tol.displacement_rel * size:.6g}"
                    )
    if skipped:
        warnings.warn(f"{case_id}: skipped surfaces of unknown features: {skipped}", stacklevel=2)
    return failures
