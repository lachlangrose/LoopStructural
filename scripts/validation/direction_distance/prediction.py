"""Test of the prediction of the task: no oracle is necessary for the distance.

The harness is ``scripts/validation/fold_frame_coordinate1.py`` with two changes:

* the truth of coordinate 1 is the travel distance ``s(x)`` along the layer, not
  the distance on ``c0 = 0`` carried along the normals,
* the constraint set "direction" has only ``t . grad(T) = 1``. It has no row
  ``grad(T) . grad(c0) = 0``.

``t`` is the projection of the constant heading ``x`` on the layer. It needs only
the normal of ``c0``, thus it is not an oracle.

The harness solves with ``cg`` to a relative tolerance of 1e-10, which takes more than
30 minutes here. This script uses a sparse LU instead (``--cg`` for the original).

    python -m scripts.validation.direction_distance.prediction
"""

from __future__ import annotations

import argparse
import csv
import logging
from pathlib import Path
import sys
import time

import numpy as np

from scripts.validation import fold_frame_coordinate1 as base

from .methods import solve_direct

OUT = Path("docs/investigations/frame-direction-distance/results")

# (orthogonal to grad c0, orthogonal to the fold axis, distance along t, oracle target)
SETS = {
    "orthogonal (now)": (1.0, 0.0, 0.0, False),
    "orthogonal + distance": (1.0, 0.0, 1.0, False),
    "direction w=0.1": (0.0, 0.0, 0.1, False),
    "direction w=1": (0.0, 0.0, 1.0, False),
    "direction w=10": (0.0, 0.0, 10.0, False),
}


class DirectP1(base.P1Interpolator):
    def solve_system(self, *args, **kwargs):
        solve_direct(self)


class DirectP2(base.P2Interpolator):
    def solve_system(self, *args, **kwargs):
        solve_direct(self)


class TravelFold(base.SimilarFold):
    """Similar fold whose coordinate 1 is the travel distance ``s(x)``."""

    def truth(self, xyz):
        c0, _, _, normal, _ = super().truth(xyz)
        heading = np.tile([1.0, 0.0, 0.0], (len(normal), 1))
        t = heading - np.einsum("ij,ij->i", heading, normal)[:, None] * normal
        t /= np.linalg.norm(t, axis=1)[:, None]
        x = np.atleast_2d(xyz)[:, 0]
        return c0, np.interp(x, *self._table), np.ones(len(x)), normal, t


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--seeds", type=int, default=3)
    parser.add_argument("--cg", action="store_true")
    args = parser.parse_args()
    if not args.cg:
        base.P1Interpolator, base.P2Interpolator = DirectP1, DirectP2
    logging.disable(logging.CRITICAL)
    base.CONSTRAINT_SETS.update(SETS)
    OUT.mkdir(parents=True, exist_ok=True)
    folds = {"travel distance s(x)": TravelFold(), "old truth (normals)": base.SimilarFold()}
    started = time.perf_counter()
    rows = []
    base.print_header()
    for label, fold in folds.items():
        methods = ["P1", "P1-fine", "P2-centroid", "P2-gauss4"]
        if "old" in label:
            methods.remove("P2-centroid")
        for constraints in SETS:
            for n_data in (4, 12, 40):
                for row in base.compare(fold, methods, constraints, n_data, range(args.seeds)):
                    rows.append({"truth": label, **row})
                    base.print_row(row, constraints[:16])
                    sys.stdout.flush()
    with open(OUT / "prediction.csv", "w", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    print(f"total {time.perf_counter() - started:.0f} s")


if __name__ == "__main__":
    main()
