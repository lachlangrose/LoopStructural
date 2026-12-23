"""Cell-by-cell slip integration (FaultSegment._integrate_cells and, for a PLI
frame, FaultSegment._integrate_tets).

The slip direction jumps at the cell faces of the frame grid. Fixed Euler steps
then move two near points that start in different cells to different places,
and the restored field jumps. A step that ends at each face makes the result
continuous.
"""

import numpy as np
import pytest

from LoopStructural import GeologicalModel
from tests.fixtures.fault_models import add_fault


def _listric_fault(interpolatortype="FDI"):
    model = GeologicalModel(np.zeros(3), np.ones(3))
    create = model.create_and_add_fault
    model.create_and_add_fault = lambda *a, **k: create(*a, interpolatortype=interpolatortype, **k)
    z = np.linspace(0.05, 0.95, 12)
    y = np.linspace(0.05, 0.95, 6)
    zz, yy = np.meshgrid(z, y, indexing="ij")
    depth = 1.0 - zz.ravel()
    points = np.column_stack([0.3 + 0.45 * depth**2, yy.ravel(), zz.ravel()])
    fault = add_fault(model, "fault", (0.5, 0.5, 0.5), 60.0, 90.0, 0.15, points=points,
                      steps=10, nelements=2000)
    model.update()
    return fault


def _pairs_across_faces(fault, n=40, eps=1e-6):
    """Point pairs either side of x faces of the gy grid (also faces of the TetMesh
    tetrahedra), in the hanging wall."""
    interpolator = fault[1].interpolator
    support = interpolator.support
    rng = np.random.default_rng(0)
    i = rng.integers(1, support.nsteps[0] - 1, n)
    local = support.origin + support.step_vector * rng.uniform(0.2, 0.8, (n, 3))
    local[:, 0] = support.origin[0] + support.step_vector[0] * i
    a = np.asarray(interpolator._reproject_points(local - [eps, 0, 0]))
    b = np.asarray(interpolator._reproject_points(local + [eps, 0, 0]))
    moved = np.abs(fault.evaluate_displacement(a)) > 1e-3
    return a[moved], b[moved]


# The P1 gradient jumps less than the trilinear one here: the Euler gap is 9x, not 20x.
@pytest.mark.parametrize("interpolatortype, ratio", [("FDI", 20), ("PLI", 5)])
def test_restored_points_are_continuous_across_cell_faces(monkeypatch, interpolatortype, ratio):
    fault = _listric_fault(interpolatortype)
    a, b = _pairs_across_faces(fault)
    assert len(a) > 5
    gap = np.linalg.norm(fault.apply_to_points(a) - fault.apply_to_points(b), axis=1)
    assert gap.max() < 5e-6  # the pairs start 2e-6 apart

    # the fixed Euler steps jump at the same faces (the reason for the change)
    monkeypatch.setattr(type(fault), "_shared_frame_members", lambda self, tetra=False: None)
    euler = np.linalg.norm(fault.apply_to_points(a) - fault.apply_to_points(b), axis=1)
    assert euler.max() > ratio * gap.max()


@pytest.mark.parametrize("interpolatortype", ["FDI", "PLI"])
def test_near_points_go_to_near_places_in_the_whole_hanging_wall(interpolatortype):
    """The gradients of two tetrahedra can point at each other: a path must not jump there."""
    fault = _listric_fault(interpolatortype)
    a = np.random.default_rng(0).uniform(0, 1, (40000, 3))
    a = a[np.abs(fault.evaluate_displacement(a)) > 1e-3]
    gap = np.linalg.norm(fault.apply_to_points(a) - fault.apply_to_points(a + [1e-7, 0, 0]), axis=1)
    assert gap.max() < 2e-5


@pytest.mark.parametrize("interpolatortype", ["FDI", "PLI"])
def test_forward_movement_undoes_the_restoration(interpolatortype):
    fault = _listric_fault(interpolatortype)
    a, _ = _pairs_across_faces(fault)
    restored = fault.apply_to_points(a)
    np.testing.assert_allclose(fault.apply_to_points(restored, reverse=True), a, atol=2e-3)
