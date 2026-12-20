"""One-off script: write the reference values of the example recipe.

Loads ``tests/native/data/example.recipe.yaml`` with the Python model, evaluates
its first feature on a 20x20x20 grid of cell centres of the model box and writes
``tests/native/data/example.reference.json``. The Rust example
``evaluate_recipe`` compares its own values with this file.

Run from the repository root with ``PYTHONPATH`` set to the repository and the
``packages/*/src`` folders::

    python tests/native/make_example_reference.py
"""

import json
from pathlib import Path

import numpy as np

from LoopStructural import GeologicalModel

ROOT = Path(__file__).resolve().parent
RECIPE = ROOT / "data" / "example.recipe.yaml"
OUT = ROOT / "data" / "example.reference.json"
CELLS = (20, 20, 20)
# Tier of spec 008 for a stored field: the value tolerance is 1e-8 of the box size.
TIER = "same-field"


def cell_centres(origin: np.ndarray, maximum: np.ndarray, cells) -> np.ndarray:
    """Return the cell centres of a box, ``x`` slowest.

    Parameters
    ----------
    origin : np.ndarray
        Lower corner of the box.
    maximum : np.ndarray
        Upper corner of the box.
    cells : tuple of int
        Number of cells on each axis.

    Returns
    -------
    np.ndarray
        Array of shape ``(prod(cells), 3)``.
    """
    step = (maximum - origin) / np.asarray(cells)
    axes = [origin[a] + (np.arange(cells[a]) + 0.5) * step[a] for a in range(3)]
    return np.stack(np.meshgrid(*axes, indexing="ij"), -1).reshape(-1, 3)


def main() -> None:
    """Write the reference file."""
    model = GeologicalModel.load_recipe(str(RECIPE))
    name = model.features[0].name
    box = model.bounding_box
    origin = np.asarray(box.origin, dtype=float)
    maximum = np.asarray(box.maximum, dtype=float)
    values = np.asarray(
        model.evaluate_feature_value(name, cell_centres(origin, maximum, CELLS)), dtype=float
    )
    # A reference must not hide an infinity.
    if np.isinf(values).any():
        raise ValueError("the reference has an infinite value; fix the model first")
    # NaN is not valid JSON: a point outside the model is written as null.
    out = {
        "feature": name,
        "grid": {
            "n": list(CELLS),
            "origin": origin.tolist(),
            "maximum": maximum.tolist(),
            "points": "centres",
        },
        "values": [None if np.isnan(v) else float(v) for v in values],
        "tier": TIER,
    }
    OUT.write_text(json.dumps(out) + "\n")
    print(name, int(np.isnan(values).sum()), "NaN of", values.size)


if __name__ == "__main__":
    main()
