"""Write the recipe digests and the expected example values for the native tests.

Run this script from the repository root with the packages on ``PYTHONPATH``::

    python tests/native/make_recipe_digests.py

It reads each recipe of ``tests/native/data/recipes`` and the example recipe, computes the
digest with the function that ``save_recipe`` uses, and writes
``tests/native/data/recipe_digests.json``. It also writes the values of the Python model of the
example recipe at five points. The Rust test ``recipe_digest`` reads the file.
"""

import json
import pathlib

import numpy as np

from LoopStructural import GeologicalModel
from LoopStructural.modelling.core._recipe_io import read_recipe_file, recipe_digest

ROOT = pathlib.Path(__file__).resolve().parents[2]
DATA = ROOT / "tests" / "native" / "data"
POINTS = [
    [3000.0, 5500.0, -100.0],
    [5000.0, 5000.0, -500.0],
    [6000.0, 2000.0, 0.0],
    [1500.0, 7000.0, -300.0],
    [8000.0, 6000.0, -50.0],
]


def main():
    """Compute the digests and the example values and write the file."""
    digests = {}
    files = sorted((DATA / "recipes").glob("*.yaml")) + [DATA / "example.recipe.yaml"]
    for path in files:
        key = path.relative_to(DATA).as_posix()
        digests[key] = recipe_digest(read_recipe_file(path))
    model = GeologicalModel.load_recipe(DATA / "example.recipe.yaml")
    values = model.evaluate_feature_value("fault", np.asarray(POINTS))
    out = {
        "digests": digests,
        "example_values": {
            "feature": "fault",
            "points": POINTS,
            "values": [float(v) for v in values],
        },
    }
    (DATA / "recipe_digests.json").write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
