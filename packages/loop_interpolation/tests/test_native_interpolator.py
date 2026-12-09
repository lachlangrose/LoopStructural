"""Exercise the direct Python interface to the shared Rust interpolators."""

import gc
import sys
import weakref

import numpy as np
import pytest

core = pytest.importorskip("loop_interpolation_core")

CORNERS = np.array([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
ELEMENTS = np.array([[0, 1, 2, 3]])
QUERY = np.array([[0.1, 0.2, 0.3], [2.0, 2.0, 2.0]])


def test_exports_shared_interpolator():
    assert hasattr(core, "Interpolator")
    assert not hasattr(core, "Problem")


def make_interpolator(method):
    if method == "fdi":
        return core.Interpolator.from_grid((0.0, 0.0, 0.0), (5, 5, 5), (0.25, 0.25, 0.25))
    return core.Interpolator.from_mesh(method, CORNERS, ELEMENTS)


@pytest.mark.parametrize(("method", "dofs"), [("fdi", 125), ("pli", 4), ("p2", 10)])
def test_direct_interpolator(method, dofs):
    interp = make_interpolator(method)
    assert interp.capabilities()["method"] == method
    assert "value" in interp.capabilities()["observations"]
    assert interp.values().size == 0
    with pytest.raises(ValueError):
        interp.evaluate(QUERY)

    interp.set_setting("tol", 1e-10)
    interp.set_setting("max_iter", 5000)
    interp.set_setting("ridge_factor", 0)
    interp.set_start(np.zeros(dofs))
    interp.add_observation("value", points=CORNERS, values=CORNERS[:, 2], weights=np.ones(4))
    interp.add_observation(
        "normal",
        points=CORNERS.ravel(),
        vectors=np.tile([0.0, 0.0, 1.0], (4, 1)),
        weights=np.ones(4),
    )
    assert interp.solve()["converged"]
    assert interp.values().shape == (dofs,)
    np.testing.assert_allclose(interp.evaluate(QUERY[:1]), [0.3], atol=1e-6)
    np.testing.assert_allclose(interp.evaluate_gradient(QUERY[:1]), [[0.0, 0.0, 1.0]], atol=1e-6)
    if method == "fdi":
        with pytest.raises(ValueError, match="outside the grid"):
            interp.evaluate(QUERY)
    else:
        assert np.isnan(interp.evaluate(QUERY)[1])
        assert np.all(np.isnan(interp.evaluate_gradient(QUERY)[1]))
    assert interp.solve()["converged"]


@pytest.mark.parametrize("method", ["fdi", "pli", "p2"])
def test_support_callback_failure_preserves_solution(method):
    interp = make_interpolator(method)
    fail = False

    def reference(points):
        if fail:
            raise LookupError("reference failed")
        return points[:, 2]

    interp.add_support_constraint(
        "fixed_values",
        weight=1.0,
        reference=reference,
        region=lambda points: np.ones(len(points), dtype=bool),
    )
    assert interp.solve()["converged"]
    previous = interp.values()
    fail = True
    with pytest.raises(LookupError, match="reference failed"):
        interp.solve()
    np.testing.assert_array_equal(interp.values(), previous)
    fail = False
    assert interp.solve()["converged"]


def test_p2_accepts_supplied_edge_nodes():
    edges = np.array([[2, 3], [0, 3], [0, 1], [1, 2], [1, 3], [0, 2]])
    nodes = np.concatenate((CORNERS, CORNERS[edges].mean(axis=1)))
    interp = core.Interpolator.from_mesh("p2", nodes, [list(range(10))])
    interp.add_observation("value", points=nodes, values=nodes[:, 2], weights=np.ones(10))
    assert interp.solve()["converged"]
    np.testing.assert_allclose(interp.evaluate(QUERY[:1]), [0.3], atol=1e-6)


def test_support_callback_cycle_can_be_collected():
    def make_cycle():
        interp = make_interpolator("pli")

        def reference(points):
            return interp.evaluate(points)

        interp.add_support_constraint(
            "fixed_values", weight=1, reference=reference, region=lambda p: np.ones(len(p), bool)
        )
        return weakref.ref(reference)

    reference = make_cycle()
    gc.collect()
    assert reference() is None


def test_invalid_inputs():
    with pytest.raises(ValueError, match="four node indices"):
        core.Interpolator.from_mesh("pli", CORNERS, [[0, 1, 2]])
    with pytest.raises(ValueError, match="must have shape"):
        make_interpolator("fdi").evaluate(np.zeros((3, 2)))
    interp = make_interpolator("fdi")
    with pytest.raises(ValueError, match="values.*expected 4"):
        interp.add_observation("value", points=CORNERS, values=np.zeros(3), weights=np.ones(4))
    interp.add_support_constraint(
        "directional_regularisation", weight=1.0, directions=lambda _: np.zeros((1, 3))
    )
    with pytest.raises(ValueError, match="support callback returned 3 values, expected 375"):
        interp.solve()


@pytest.mark.parametrize("method", ["fdi", "pli", "p2"])
@pytest.mark.parametrize("native_setup", [True, False])
def test_existing_interpolator_uses_shared_binding(method, native_setup, monkeypatch):
    from loop_interpolation import (
        FiniteDifferenceInterpolator,
        P1Interpolator,
        P2Interpolator,
        P2UnstructuredTetMesh,
        StructuredGrid,
        TetMesh,
    )

    monkeypatch.setitem(sys.modules, "loop_model_core", None)
    grid = {"origin": np.zeros(3), "step_vector": np.full(3, 0.5), "nsteps_cells": np.full(3, 2)}
    if method == "fdi":
        interp = FiniteDifferenceInterpolator(StructuredGrid(**grid))
    elif method == "pli":
        interp = P1Interpolator(TetMesh(**grid))
    else:
        interp = P2Interpolator(P2UnstructuredTetMesh(**grid))
    if native_setup:
        interp.solver = "native"
    points = interp.support.nodes
    interp.set_value_constraints(np.column_stack((points, points[:, 2], np.ones(len(points)))))
    interp.setup_interpolator()
    assert bool(interp.constraints) is not native_setup
    assert interp.solve_system(solver="native", tol=1e-9)
    assert interp.latest_native_report["converged"]
    query = np.array([[0.17, 0.24, 0.31], [0.71, 0.57, 0.83]])
    np.testing.assert_allclose(interp.evaluate_value(query), query[:, 2], atol=1e-6)
    np.testing.assert_allclose(interp.evaluate_gradient(query), [[0, 0, 1]] * 2, atol=1e-6)


def test_native_p1_uses_assembled_solver_with_bounds():
    interp = make_interpolator("pli")
    assert "assembled_normal" not in interp.capabilities()["settings"]
    with pytest.raises(NotImplementedError, match="assembled_normal"):
        interp.set_setting("assembled_normal", False)
    interp.add_observation(
        "value", points=CORNERS, values=CORNERS[:, 2], weights=np.ones(len(CORNERS))
    )
    interp.add_observation(
        "value_bound",
        points=QUERY[:1],
        lower=np.array([0.5]),
        upper=np.array([np.inf]),
        weights=np.ones(1),
    )
    assert interp.solve()["converged"]
    assert interp.evaluate(QUERY[:1])[0] >= 0.499
