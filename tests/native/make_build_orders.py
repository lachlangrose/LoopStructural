"""Write the recipe examples and their build order for the Rust tests.

For each example model of ``tests/integration/recipe_examples.py`` this script
writes the recipe as YAML in ``tests/native/data/recipes`` and writes the
build order of Python to ``tests/native/data/build_orders.json``.
The key of an entry is the path of the recipe file, relative to
``tests/native/data``.

Run it from the repository root:
``python tests/native/make_build_orders.py``
"""

import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DATA = ROOT / "tests" / "native" / "data"


def main() -> int:
    """Write the recipe files and ``build_orders.json``.

    Returns
    -------
    int
        0 when the files are written.
    """
    sys.path.insert(0, str(ROOT))
    from LoopStructural.modelling.core._recipe_io import dump_recipe_yaml
    from LoopStructural.modelling.core._recipe_loader import build_order
    from LoopStructural.modelling.core._recipe_schema import validate_recipe
    from tests.integration.recipe_examples import CASES

    (DATA / "recipes").mkdir(parents=True, exist_ok=True)
    orders = {}
    for name, build in CASES.items():
        try:
            model = build()
        except Exception as error:  # a missing optional package skips the case
            print(f"skip {name}: {type(error).__name__}: {error}")
            continue
        recipe = model.to_recipe_dict()
        key = f"recipes/{name}.yaml"
        (DATA / key).write_text(dump_recipe_yaml(recipe), encoding="utf-8")
        orders[key] = build_order(validate_recipe(recipe))
    (DATA / "build_orders.json").write_text(
        json.dumps(orders, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(orders)} recipes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
