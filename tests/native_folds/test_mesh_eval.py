"""Native evaluation of P1 and P2 tetrahedral fields against the Python path."""

from __future__ import annotations

import itertools

import numpy as np
import pandas as pd
from LoopStructural.common.supports import P2TetMesh, P2UnstructuredTetMesh, TetMesh

from LoopStructural import GeologicalModel
from LoopStructural.datasets import load_noddy_single_fold
from LoopStructural.modelling.features import StructuralFrame

_MESHES = (TetMesh, P2TetMesh, P2UnstructuredTetMesh)


def _p2_model() -> GeologicalModel:
    """Build a small P2 fold model with the Python build."""
    data, boundary = load_noddy_single_fold()
    mdata = pd.concat([data[:100], data[data["feature_name"] == "s1"]])
    model = GeologicalModel(boundary[0, :], boundary[1, :])
    model.set_model_data(mdata)
    frame = model.create_and_add_fold_frame("s1", nelements=500)
    model.create_and_add_folded_foliation(
        "s0",
        fold_frame=frame,
        nelements=500,
        fold_axis=[-6.51626577e-06, -5.00013645e-01, -8.66017526e-01],
        limb_wl=1,
        interpolatortype="P2Fold",
    )
    model.update()
    return model


def _an_fold(case_model) -> GeologicalModel:
    """Build ``an_fold`` with the Python build."""
    model = case_model("an_fold", False)
    model.update()
    return model


def _mesh_features(model: GeologicalModel) -> list:
    """Return the features of a model with a tetrahedral mesh."""
    found = []
    for feature in model.features:
        for member in (
            [feature[i] for i in range(3)] if isinstance(feature, StructuralFrame) else [feature]
        ):
            support = getattr(
                getattr(getattr(member, "builder", None), "interpolator", None), "support", None
            )
            if isinstance(support, _MESHES):
                found.append(member)
    return found


def _points(model: GeologicalModel, feature) -> tuple[np.ndarray, np.ndarray, float]:
    """Return 2000 random points, and 200 face and node points, and the box size."""
    low = np.asarray(model.bounding_box.origin, float)
    high = np.asarray(model.bounding_box.maximum, float)
    rng = np.random.default_rng(0)
    random = rng.uniform(low, high, (2000, 3))
    support = feature.builder.interpolator.support
    elements = np.asarray(support.elements)[:, :4]
    nodes = np.asarray(support.nodes)
    # The face points are the centres of 3 of the 4 corners of an element.
    faces = np.array(
        [
            nodes[elements[e, list(c)]].mean(axis=0)
            for e, c in zip(
                rng.integers(0, len(elements), 100),
                itertools.cycle(itertools.combinations(range(4), 3)),
            )
        ]
    )
    corners = nodes[rng.integers(0, len(nodes), 100)]
    return random, np.vstack([faces, corners]), float(np.max(high - low))


def _both(model: GeologicalModel, call):
    """Return the result of ``call()`` with the native model on and off."""
    model._native_model_enabled = True
    on = call()
    assert model._native is not None
    model._native_model_enabled = False
    off = call()
    model._native_model_enabled = None
    return on, off


def _check(model: GeologicalModel, feature, name: str) -> None:
    random, special, size = _points(model, feature)
    for points in (random, special):
        on, off = _both(model, lambda points=points: feature.evaluate_value(points))
        np.testing.assert_allclose(on, off, rtol=0, atol=1e-8 * size, equal_nan=True)
        assert np.array_equal(np.isnan(on), np.isnan(off)), name
        on, off = _both(model, lambda points=points: feature.evaluate_gradient(points))
        # Per point: the norm of the difference is at most 1e-6 of the norm of the Python gradient.
        # The floor of 1e-12 is for exact zero gradients.
        difference = np.linalg.norm(on - off, axis=1)
        bound = 1e-6 * np.linalg.norm(off, axis=1) + 1e-12
        assert np.all((difference <= bound) | np.isnan(difference)), name
        assert np.array_equal(np.isnan(on), np.isnan(off)), name
    outside = np.asarray(model.bounding_box.maximum, float) + size
    assert np.isnan(feature.evaluate_value(outside[None, :])).all()
    model._native_model_enabled = True
    assert np.isnan(feature.evaluate_value(outside[None, :])).all()
    assert np.isnan(feature.evaluate_gradient(outside[None, :])).all()
    model._native_model_enabled = None


def _tie_rule(model: GeologicalModel, feature) -> None:
    """The native gradient on a face or a node is the gradient of the Python element."""
    _, special, _ = _points(model, feature)
    interpolator = feature.builder.interpolator
    support = interpolator.support
    _verts, _c, elements, inside = support.get_element_for_location(special)
    elements, inside = np.asarray(elements), np.asarray(inside, bool)
    # The Python feature gives NaN outside the interpolator bounding box. The mesh can be larger.
    box = interpolator.bounding_box
    inside &= np.all((special >= box.origin) & (special <= box.maximum), axis=1)
    # The interpolator picks the element in the same way as the Python feature.
    expected = interpolator.evaluate_gradient(special[inside])
    model._native_model_enabled = True
    native = feature.evaluate_gradient(special)
    assert model._native is not None
    model._native_model_enabled = None
    np.testing.assert_allclose(native[inside], expected, rtol=0, atol=1e-10)


def test_p1_fields(native_fold_on, case_model):
    """P1 fields of ``an_fold`` agree with the Python path."""
    model = _an_fold(case_model)
    features = _mesh_features(model)
    assert features
    for feature in features:
        _check(model, feature, feature.name)
        _tie_rule(model, feature)


def test_p2_fields(native_fold_on):
    """P2 fields of a small P2 fold model agree with the Python path."""
    model = _p2_model()
    features = [
        f
        for f in _mesh_features(model)
        if isinstance(f.builder.interpolator.support, P2UnstructuredTetMesh)
    ]
    assert features
    for feature in features:
        _check(model, feature, feature.name)
        _tie_rule(model, feature)
