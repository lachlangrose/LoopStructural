"""Tests of the `loop_common_core` Python binding."""
import math

import pytest

loop_common_core = pytest.importorskip("loop_common_core")


def _rot_z(angle):
    c, s = math.cos(angle), math.sin(angle)
    return [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]


def test_bounding_box():
    box = loop_common_core.BoundingBox([0, 0, 0], [1, 2, 3])
    assert list(box.origin) == [0, 0, 0]
    assert list(box.maximum) == [1, 2, 3]
    assert box.contains([0.5, 1.0, 1.0])
    assert not box.contains([1.5, 1.0, 1.0])


def test_bounding_box_not_positive():
    with pytest.raises(ValueError):
        loop_common_core.BoundingBox([0, 0, 0], [0, 1, 1])


def test_rigid_transform_round_trip():
    t = loop_common_core.RigidTransform([1.0, 2.0, 3.0], _rot_z(0.7))
    p = [4.0, -1.0, 2.5]
    back = t.to_world(t.to_local(p))
    assert back == pytest.approx(p, abs=1e-12)
    v = [1.0, 0.0, 0.0]
    assert t.vector_to_world(t.vector_to_local(v)) == pytest.approx(v, abs=1e-12)
    assert t.vector_to_local(v) != pytest.approx(v)


def test_rigid_transform_bad_rotation():
    with pytest.raises(ValueError):
        loop_common_core.RigidTransform([0, 0, 0], [[2, 0, 0], [0, 1, 0], [0, 0, 1]])


def test_grid_trilinear_coeffs():
    grid = loop_common_core.StructuredGrid3D([0, 0, 0], [3, 3, 3], [1.0, 1.0, 1.0])
    idx, w = grid.trilinear_coeffs([0.5, 0.5, 0.5])
    assert len(idx) == 8 and len(w) == 8
    assert sum(w) == pytest.approx(1.0)
    assert grid.trilinear_coeffs([10.0, 0.5, 0.5]) is None
