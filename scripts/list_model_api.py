"""List the public API of ``GeologicalModel`` as JSON.

Run this script ONCE on a checkout of the 1.x base commit. Do not run it
again on the 2.0 branch. The output file is the reference list for
``tests/test_api_compat.py``.

Examples
--------
    PYTHONPATH=<1.x checkout> python scripts/list_model_api.py \
        tests/data/geological_model_api_1x.json
"""

import inspect
import json
import sys
from typing import List


def list_public_names(cls: type) -> List[str]:
    """Return the sorted public member names of a class.

    Parameters
    ----------
    cls : type
        Class to inspect.

    Returns
    -------
    list of str
        Names without a leading underscore. Methods, classes and
        properties are all included.
    """
    return sorted(n for n, _ in inspect.getmembers(cls) if not n.startswith("_"))


def main(argv: List[str]) -> None:
    """Write the name list to the file given in ``argv[1]``."""
    from LoopStructural import GeologicalModel

    out = argv[1] if len(argv) > 1 else "tests/data/geological_model_api_1x.json"
    names = list_public_names(GeologicalModel)
    with open(out, "w") as f:
        json.dump({"class": "GeologicalModel", "names": names}, f, indent=2)
        f.write("\n")
    print("wrote %d names to %s" % (len(names), out))


if __name__ == "__main__":
    main(sys.argv)
