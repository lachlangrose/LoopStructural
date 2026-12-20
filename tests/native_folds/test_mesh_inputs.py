"""Tests for ``_native.mesh_inputs`` (spec 011, D8, OP2, OP12)."""

from __future__ import annotations

import numpy as np
import pytest
from loop_interpolation import (
    P1Interpolator,
    P2FoldInterpolator,
    P2Interpolator,
    P2UnstructuredTetMesh,
    TetMesh,
    _native,
)


class _Fold:
    def get_deformed_orientation(self, points):
        n = len(points)
        return tuple(np.tile(v, (n, 1)) for v in ([0, 0, 1.0], [0, 1.0, 0], [1.0, 0, 0]))


def _p2_mesh():
    return P2UnstructuredTetMesh(
        origin=np.zeros(3), step_vector=np.ones(3), nsteps_cells=np.array([2, 2, 2])
    )


def test_p1_weights():
    i = P1Interpolator(
        TetMesh(origin=np.zeros(3), step_vector=np.ones(3), nsteps=np.array([3, 3, 3]))
    )
    out = _native.mesh_inputs(i, {"regularisation": 0.5, "npw": 3.0}, {"ridge_factor": 0.0}, 1e-6)
    assert out["weights"]["cgw"] == 0.5 and out["weights"]["npw"] == 3.0
    assert out["fold_weights"] is None
    assert out["ridge_factor"] == 0.0
    assert out["settings"]["tol"] == 1e-6


def test_p2_default_ridge_and_steepness():
    out = _native.mesh_inputs(P2Interpolator(_p2_mesh()), {"steepness_weight": 0.2}, {}, None)
    assert out["ridge_factor"] == 1e-8
    assert out["weights"]["steepness"] == 0.2


def test_fold_weights_follow_add_fold_constraints(monkeypatch):
    i = P2FoldInterpolator(_p2_mesh(), fold=_Fold())
    calls = []
    monkeypatch.setattr(i, "add_fold_constraints", lambda **kw: calls.append(kw), raising=True)
    # spy on the Python build: it gets the keywords of fold_weights
    i.setup_interpolator(fold_weights={"fold_orientation": 3.0, "sample_rule": "centroid"})
    monkeypatch.undo()
    out = _native.mesh_inputs(
        i, {"fold_weights": {"fold_orientation": 3.0, "sample_rule": "centroid"}}, {}, None
    )
    fw = out["fold_weights"]
    assert calls[0] == {"fold_orientation": 3.0, "sample_rule": "centroid"}
    assert fw["orientation"] == 3.0 and fw["sample_rule"] == "centroid"
    assert fw["axis"] == 10.0 and fw["norm"] == -1.0 and fw["alignment"] == "warn"


@pytest.mark.parametrize(
    "kwargs,name",
    [
        (
            {"directional_regularisation": [{"weight": 1.0, "direction": np.zeros((1, 3))}]},
            "directional_regularisation",
        ),
        ({"use_regularisation_weight_scale": True}, "use_regularisation_weight_scale"),
        ({"operators": 1}, "operators"),
        ({"region": 1}, "region"),
        ({"inequality": 1}, "inequality"),
        ({"interface": 1}, "interface"),
        ({"steepness_wtfunc": len}, "steepness_wtfunc"),
        ({"fold_weights": {"mask_fn": len}}, "mask_fn"),
    ],
)
def test_unsupported(kwargs, name):
    i = P2FoldInterpolator(_p2_mesh(), fold=_Fold())
    with pytest.raises(NotImplementedError, match=name):
        _native.mesh_inputs(i, kwargs, {}, None)
