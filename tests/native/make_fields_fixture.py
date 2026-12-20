"""Write the example recipe and its solved-field file for the native tests.

Run this script from the repository root with the package on ``PYTHONPATH``::

    python tests/native/make_fields_fixture.py

It builds the example ``fault_1_fault_only`` of spec 012 and writes
``tests/native/data/example.recipe.yaml`` and
``tests/native/data/example.recipe.fields.npz``. It prints the facts that the
Rust test ``fields_file`` uses as literals.
"""

import json
import pathlib
import sys

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests" / "integration"))

from recipe_examples import CASES  # noqa: E402

from LoopStructural.modelling.core._recipe_io import recipe_digest  # noqa: E402


def main():
    """Build the example, write both files and print the facts of the npz file."""
    model = CASES["fault_1_fault_only"]()
    out = ROOT / "tests" / "native" / "data" / "example.recipe.yaml"
    model.save_recipe(out, solved_fields=True)
    npz = out.parent / "example.recipe.fields.npz"
    with np.load(npz) as archive:
        metadata = json.loads(str(archive["__metadata__"]))
        print("digest", metadata["recipe_sha256"])
        for name, info in metadata["fields"].items():
            c = archive[name]
            print(name, json.dumps(info))
            print(
                "  len",
                c.shape[0],
                "first3",
                [repr(float(v)) for v in c[:3]],
                "last",
                repr(float(c[-1])),
                "sum",
                repr(float(c.sum())),
            )
    print("bytes", out.stat().st_size, npz.stat().st_size)
    from LoopStructural.modelling.core._recipe_io import read_recipe_file

    print("check", recipe_digest(read_recipe_file(out)))


if __name__ == "__main__":
    main()
