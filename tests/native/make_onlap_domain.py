"""Write the reference files of the model ``onlap_domain`` for the Rust tests.

The script builds ``onlap_domain`` with ``tests/fault_evaluation/models.py`` (the
solved fields are loaded, there is no solve) and writes, in
``packages/loop_model_core/tests/data/onlap_domain/``:

- ``recipe.yaml``: the recipe of the model, with ``data_reference="data.csv"``.
- ``data.csv``: the data table of the model.
- ``reference.npz``: the 166 ``points`` and the ``model_ids`` of
  ``tests/fault_evaluation/data/onlap_domain.npz``, and the value of each feature at
  the points. The key of a value is ``feature::<name>::value``.

Run it from the repository root:
``python tests/native/make_onlap_domain.py``
"""

from __future__ import annotations

import importlib.util
import pathlib
import sys
from types import ModuleType

import numpy as np

from LoopStructural.modelling.core._recipe_io import write_recipe_file

ROOT = pathlib.Path(__file__).resolve().parents[2]
SOURCE = ROOT / "tests" / "fault_evaluation" / "data" / "onlap_domain.npz"
OUT = ROOT / "packages" / "loop_model_core" / "tests" / "data" / "onlap_domain"


def _models() -> ModuleType:
    """Load ``tests/fault_evaluation/models.py``.

    Returns
    -------
    ModuleType
        The module that makes the model ``onlap_domain``.
    """
    path = ROOT / "tests" / "fault_evaluation" / "models.py"
    spec = importlib.util.spec_from_file_location("fault_evaluation_models", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main(out: pathlib.Path = OUT) -> int:
    """Write the 3 files of ``onlap_domain``.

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
    model = _models().build_model("onlap_domain")
    write_recipe_file(model.to_recipe_dict(data_reference="data.csv"), out / "recipe.yaml")
    model.data.to_csv(out / "data.csv", index=False)
    with np.load(SOURCE) as archive:
        arrays = {"points": archive["points"], "model_ids": archive["model_ids"]}
        arrays.update({key: archive[key] for key in archive.files if key.endswith("::value")})
    np.savez_compressed(out / "reference.npz", **arrays)
    print(f"wrote {len(arrays)} arrays")
    return 0


if __name__ == "__main__":
    sys.exit(main())
