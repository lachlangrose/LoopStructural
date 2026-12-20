"""Solved-field file for a P2 fold model."""

from __future__ import annotations

import numpy as np
import pandas as pd
import pytest

from LoopStructural import GeologicalModel
from LoopStructural.datasets import load_noddy_single_fold
from LoopStructural.modelling.core._recipe_io import load_solved_fields, save_solved_fields


def _build() -> tuple:
    data, bounds = load_noddy_single_fold()
    model = GeologicalModel(bounds[0], bounds[1])
    model.set_model_data(pd.concat([data[:100], data[data["feature_name"] == "s1"]]))
    frame = model.create_and_add_fold_frame("s1", nelements=300, buffer=0.2)
    folded = model.create_and_add_folded_foliation(
        "s0",
        fold_frame=frame,
        interpolatortype="P2Fold",
        nelements=100,
        buffer=0.0,
        fold_axis=[-6.51626577e-06, -5.00013645e-01, -8.66017526e-01],
        limb_wl=1,
        fold_weights={"sample_rule": "gauss4"},
        solver="cg",
        solver_kwargs={"maxiter": 20000, "rtol": 1e-8},
    )
    model.update()
    return model, folded, bounds


def test_p2_round_trip_and_node_count(tmp_path):
    model, folded, bounds = _build()
    recipe = {"name": "p2"}
    path = tmp_path / "p2.fields.npz"
    save_solved_fields(model, path, recipe)
    points = np.random.default_rng(0).uniform(bounds[0], bounds[1], (1000, 3))
    expected = folded.evaluate_value(points)

    fresh, fresh_folded, _ = _build()
    interpolator = fresh_folded.builder.interpolator
    interpolator.c = np.zeros_like(interpolator.c)
    load_solved_fields(fresh, path, recipe)
    np.testing.assert_allclose(fresh_folded.evaluate_value(points), expected, atol=1e-12)

    # A values array of a different length must fail with the feature name.
    with np.load(path) as archive:
        arrays = {k: archive[k] for k in archive.files}
    arrays["s0"] = arrays["s0"][:-1]
    bad = tmp_path / "bad.fields.npz"
    np.savez_compressed(bad, **arrays)
    with pytest.raises(ValueError, match="s0"):
        load_solved_fields(fresh, bad, recipe)
