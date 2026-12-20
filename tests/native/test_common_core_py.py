"""Tests of the `loop_common_core` Python binding."""

import math

import numpy as np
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
    with pytest.raises(ValueError) as info:
        loop_common_core.BoundingBox([0, 0, 0], [0, 1, 1])
    assert "bounding_box" in str(info.value)


def test_rigid_transform_round_trip():
    t = loop_common_core.RigidTransform([1.0, 2.0, 3.0], _rot_z(0.7))
    p = [4.0, -1.0, 2.5]
    back = t.to_world(t.to_local(p))
    assert back == pytest.approx(p, abs=1e-12)
    v = [1.0, 0.0, 0.0]
    assert t.vector_to_world(t.vector_to_local(v)) == pytest.approx(v, abs=1e-12)
    assert t.vector_to_local(v) != pytest.approx(v)


def test_rigid_transform_bad_rotation():
    with pytest.raises(ValueError) as info:
        loop_common_core.RigidTransform([0, 0, 0], [[2, 0, 0], [0, 1, 0], [0, 0, 1]])
    assert str(info.value)
    assert "rotation" in str(info.value)


def test_rigid_transform_fixed_case_z_rotation():
    # R = 90 degrees about z = [[0,-1,0],[1,0,0],[0,0,1]], origin [1,2,3].
    # Rule: local = R (p - origin); world = R^T q + origin.
    rot = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
    t = loop_common_core.RigidTransform([1.0, 2.0, 3.0], rot)
    # p - origin = [3, -3, -0.5]; R (p - origin) = [3, 3, -0.5].
    assert list(t.to_local([4.0, -1.0, 2.5])) == pytest.approx([3.0, 3.0, -0.5], abs=1e-12)
    # R^T [1, 0, 0] = [0, -1, 0]; add origin: [1, 1, 3].
    assert list(t.to_world([1.0, 0.0, 0.0])) == pytest.approx([1.0, 1.0, 3.0], abs=1e-12)
    # R [1, 2, 3] = [-2, 1, 3]; R^T [1, 2, 3] = [2, -1, 3]. No origin shift.
    assert list(t.vector_to_local([1.0, 2.0, 3.0])) == pytest.approx([-2.0, 1.0, 3.0], abs=1e-12)
    assert list(t.vector_to_world([1.0, 2.0, 3.0])) == pytest.approx([2.0, -1.0, 3.0], abs=1e-12)
    # The round trip must return the start point.
    p = [4.0, -1.0, 2.5]
    assert list(t.to_world(t.to_local(p))) == pytest.approx(p, abs=1e-12)


def test_rigid_transform_fixed_case_two_axes():
    # R = Rx(90) Rz(90) = [[0,-1,0],[0,0,-1],[1,0,0]] (z first, then x).
    rot = [[0.0, -1.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]]
    origin = [1.0, 2.0, 3.0]
    t = loop_common_core.RigidTransform(origin, rot)
    p = [4.0, -1.0, 2.5]
    # p - origin = [3, -3, -0.5]; R (p - origin) = [3, 0.5, 3].
    assert list(t.to_local(p)) == pytest.approx([3.0, 0.5, 3.0], abs=1e-12)
    r = np.array(rot)
    o = np.array(origin)
    q = np.array([0.3, -2.0, 5.0])
    assert list(t.to_local(list(q))) == pytest.approx(list(r @ (q - o)), abs=1e-12)
    assert list(t.to_world(list(q))) == pytest.approx(list(r.T @ q + o), abs=1e-12)
    assert list(t.vector_to_local(list(q))) == pytest.approx(list(r @ q), abs=1e-12)
    assert list(t.vector_to_world(list(q))) == pytest.approx(list(r.T @ q), abs=1e-12)
    # A swapped R and R^T must give a different answer for this rotation.
    assert list(r.T @ (q - o)) != pytest.approx(list(r @ (q - o)), abs=1e-6)


_CORNER_OFFSETS = [0, 1, 3, 4, 9, 10, 12, 13]  # di + 3 dj + 9 dk, x fastest


def _grid():
    return loop_common_core.StructuredGrid3D([0, 0, 0], [3, 3, 3], [1.0, 1.0, 1.0])


def test_grid_trilinear_coeffs_inside_point():
    # Cell (0,0,0); t = (0.25, 0.5, 0.75); wx = (.75,.25), wy = (.5,.5), wz = (.25,.75).
    idx, w = _grid().trilinear_coeffs([0.25, 0.5, 0.75])
    assert list(idx) == _CORNER_OFFSETS
    expected = [0.09375, 0.03125, 0.09375, 0.03125, 0.28125, 0.09375, 0.28125, 0.09375]
    assert list(w) == pytest.approx(expected, abs=1e-12)
    assert sum(w) == pytest.approx(1.0, abs=1e-12)


def test_grid_trilinear_coeffs_second_cell():
    # Cell (1,0,1), base node 1 + 0 + 9 = 10; t = (0.5, 0.25, 0.75).
    idx, w = _grid().trilinear_coeffs([1.5, 0.25, 1.75])
    assert list(idx) == [10 + o for o in _CORNER_OFFSETS]
    expected = [0.09375, 0.09375, 0.03125, 0.03125, 0.28125, 0.28125, 0.09375, 0.09375]
    assert list(w) == pytest.approx(expected, abs=1e-12)


def test_grid_trilinear_coeffs_upper_face_point():
    # Point on the upper corner: cell (1,1,1), t = (1,1,1); only the last corner has weight.
    idx, w = _grid().trilinear_coeffs([2.0, 2.0, 2.0])
    assert list(idx) == [13, 14, 16, 17, 22, 23, 25, 26]
    assert list(w) == pytest.approx([0, 0, 0, 0, 0, 0, 0, 1.0], abs=1e-12)


def test_grid_trilinear_coeffs_outside_point():
    assert _grid().trilinear_coeffs([10.0, 0.5, 0.5]) is None
    assert _grid().trilinear_coeffs([-0.5, 0.5, 0.5]) is None
    assert _grid().trilinear_coeffs([0.5, 2.5, 0.5]) is None
