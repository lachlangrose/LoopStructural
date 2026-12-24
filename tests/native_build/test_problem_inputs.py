"""``_native.problem_inputs`` gives the rows and weights of the module mapping."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import pytest

pytest.importorskip("loop_interpolation_core")

from loop_interpolation import FiniteDifferenceInterpolator, StructuredGrid, _native

# The field of solve() on the base branch (spec 010 at 921b960b, macOS arm64).
# The old sha256 of np.round(c, 10) matched neither macOS nor Linux, which
# differ past the 10th digit, so the test compares with a tolerance. The solve
# stops at a residual of 1e-10; Linux differs from macOS by about 1.2e-9.
BASE_FIELD = Path(__file__).with_name("solve_field_010.npy")


def _make():
    grid = StructuredGrid(
        origin=np.zeros(3), nsteps=np.array([6, 6, 6]), step_vector=np.full(3, 0.2)
    )
    interpolator = FiniteDifferenceInterpolator(grid)
    rng = np.random.default_rng(1)

    def points(n):
        return rng.uniform(0.1, 0.9, (n, 3))

    value = np.c_[points(5), rng.normal(size=5), np.ones(5)]
    value[1, 4] = 0  # weight 0: dropped
    gradient = np.c_[points(4), rng.normal(size=(4, 3)), np.ones(4)]
    gradient[0, 3:6] = 0  # zero norm: dropped
    normal = np.c_[points(3), rng.normal(size=(3, 3)), np.full(3, 2.0)]
    tangent = np.c_[points(3), rng.normal(size=(3, 3)), np.ones(3)]
    interface = np.c_[points(5), [0, 0, 0, 1, 2]]  # id 1 and 2 have one point: dropped
    bounds = np.c_[points(2), np.full(2, -1.0), np.full(2, 1.0)]
    pairs = np.c_[points(5), [0, 0, 1, 1, 1]]
    tables = dict(
        value=value,
        gradient=gradient,
        normal=normal,
        tangent=tangent,
        interface=interface,
        inequality=bounds,
        inequality_pairs=pairs,
    )
    for family, table in tables.items():
        interpolator.data[family] = table
    return interpolator


def test_rows_and_weights():
    interpolator = _make()
    inputs = _native.problem_inputs(interpolator, {}, {}, 1e-10)
    cpw, gpw, npw, tpw, ipw = (
        interpolator.interpolation_weights[k] for k in ("cpw", "gpw", "npw", "tpw", "ipw")
    )
    assert inputs["value"]["rows"].tolist() == [0, 2, 3, 4]
    assert np.array_equal(inputs["value"]["weights"], np.full(4, cpw))
    assert inputs["gradient"]["rows"].tolist() == [1, 2, 3]
    assert np.array_equal(inputs["gradient"]["weights"], np.full(3, gpw))
    assert inputs["normal"]["rows"].tolist() == [0, 1, 2]
    assert np.allclose(inputs["normal"]["weights"], np.full(3, npw / 3.0 * 2.0))
    assert inputs["tangent"]["rows"].tolist() == [0, 1, 2]
    assert np.array_equal(inputs["tangent"]["weights"], np.full(3, tpw))
    assert inputs["interface"]["rows"].tolist() == [0, 1, 2]
    assert inputs["interface"]["weight"] == abs(ipw)
    assert inputs["value_bound"]["rows"].tolist() == [0, 1]
    pair = inputs["pair_bound"]
    # each point of id 0 (rows 0, 1) with each point of id 1 (rows 2, 3, 4)
    assert pair["a"].tolist() == [0, 0, 0, 1, 1, 1]
    assert pair["b"].tolist() == [2, 3, 4, 2, 3, 4]
    assert np.all(pair["lower"] == -np.inf)
    assert inputs["regularisation"]["dxy"] == interpolator.interpolation_weights["dxy"] / 4.0
    assert inputs["ridge_factor"] is None
    assert inputs["settings"]["tol"] == 1e-10


def test_solve_field_is_unchanged():
    interpolator = _make()
    # The mode "star" keeps the weight of a contact, as on the base branch.
    interpolator.interface_pair_mode = "star"
    assert _native.solve(interpolator, 1e-10, {})
    np.testing.assert_allclose(interpolator.c, np.load(BASE_FIELD), rtol=0, atol=1e-8)
