"""Write the Python reference of the element stepping of a PLI fault for the Rust tests.

The model is the listric fault of ``tests/unit/modelling/test_fault_cell_stepping.py``
with ``interpolatortype="PLI"``: the three frame members are P1 fields on one
``TetMesh``. The script writes ``packages/loop_model_core/tests/data/pli_stepping/listric.npz``
with the keys:

- ``origin``, ``nsteps``, ``step_vector``: the ``TetMesh`` (nodes on each axis).
- ``local_origin``, ``local_rotation``: the bounding box frame of the interpolators.
- ``values0``, ``values1``, ``values2``: the node values of the three members.
- ``displacement``: the displacement of the fault.
- ``points``: the query points (some NaN, some outside the mesh).
- ``restore::<block>`` and ``forward::<block>``: ``apply_to_points`` of the points, with
  ``reverse`` false and true, for the blocks ``none``, ``hanging`` (+1) and ``foot`` (-1).

The profile is ``constant_profile`` of ``tests/fixtures/fault_models.py``. The members have
no regions. The script uses the Python path (no native fault kernel).

Run it from the repository root:
``python -m tests.native.make_pli_stepping_fixture``
"""

import os
import pathlib

import numpy as np

os.environ["LOOPSTRUCTURAL_NATIVE_FAULTS"] = "0"

from LoopStructural import GeologicalModel
from tests.fixtures.fault_models import add_fault

OUT = (
    pathlib.Path(__file__).resolve().parents[2]
    / "packages/loop_model_core/tests/data/pli_stepping/listric.npz"
)
BLOCKS = {"none": None, "hanging": {"fault": 1}, "foot": {"fault": -1}}


def listric_pli():
    """Return the listric fault with a PLI frame."""
    model = GeologicalModel(np.zeros(3), np.ones(3))
    z = np.linspace(0.05, 0.95, 12)
    y = np.linspace(0.05, 0.95, 6)
    zz, yy = np.meshgrid(z, y, indexing="ij")
    depth = 1.0 - zz.ravel()
    points = np.column_stack([0.3 + 0.45 * depth**2, yy.ravel(), zz.ravel()])
    create = model.create_and_add_fault
    model.create_and_add_fault = lambda *a, **k: create(*a, interpolatortype="PLI", **k)
    fault = add_fault(model, "fault", (0.5, 0.5, 0.5), 60.0, 90.0, 0.15, points=points,
                      steps=10, nelements=2000)
    model.update()
    return fault


def main(out: pathlib.Path = OUT) -> int:
    fault = listric_pli()
    if fault._shared_frame_members(tetra=True) is None:
        raise RuntimeError("the frame does not use the element stepping")
    if any(len(fault[i].regions) for i in range(3)):
        raise RuntimeError("the Rust test assumes members without regions")
    interpolators = [fault[i].interpolator for i in range(3)]
    support = interpolators[0].support
    box = interpolators[0].bounding_box
    rng = np.random.default_rng(0)
    points = rng.uniform(-0.1, 1.1, (1500, 3))
    points[:5] = np.nan
    arrays = {
        "origin": np.asarray(support.origin, dtype=float),
        "nsteps": np.asarray(support.nsteps, dtype=float),
        "step_vector": np.asarray(support.step_vector, dtype=float),
        "local_origin": np.asarray(box.local_origin, dtype=float),
        "local_rotation": np.asarray(box.local_rotation, dtype=float),
        "displacement": np.array([float(fault.displacement)]),
        "points": points,
    }
    for i, interpolator in enumerate(interpolators):
        arrays[f"values{i}"] = np.asarray(interpolator.c, dtype=float)
    for name, block in BLOCKS.items():
        arrays[f"restore::{name}"] = fault.apply_to_points(points, block=block)
        arrays[f"forward::{name}"] = fault.apply_to_points(points, reverse=True, block=block)
    out.parent.mkdir(parents=True, exist_ok=True)
    np.savez(out, **arrays)
    print(f"wrote {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
