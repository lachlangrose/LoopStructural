"""Fold weights of the native build that change the job or its target (D5, D10, OP11)."""

from __future__ import annotations

import logging

import numpy as np
import pytest

from LoopStructural import GeologicalModel

pytestmark = pytest.mark.usefixtures("native_fold_on")


def _case(case_id: str) -> GeologicalModel:
    """Load a golden case with the native build on."""
    from tests.model_golden.cases import get_case

    model = GeologicalModel.load_recipe(get_case(case_id).recipe_path, solved_fields=False)
    model._native_model_enabled = True
    model._native_build_enabled = True
    return model


def test_zero_normalisation_gives_gradient_rows():
    """``fold_normalisation = 0`` gives a job with gradient data and no normal data."""
    from LoopStructural.modelling.core import _native_build, _native_model

    model = _case("an_fold")
    frame = model["s1"]
    frame.builder.up_to_date()
    builder = model["s0"].builder
    builder.update_build_arguments({"fold_weights": {"fold_normalisation": 0.0}})
    state = _native_model._sync(model, [frame[i] for i in range(3)])
    job = _native_build.make_job(model["s0"], state, state.native.feature_count)
    assert len(job["data"]["gradient"]) > 0
    assert len(job["data"]["normal"]) == 0


def _solve(caplog, alignment: str, invert: bool) -> tuple[np.ndarray, str]:
    """Build the fold case natively. Return the node values of ``s0`` and the log text."""
    model = _case("an_fold")
    builder = model["s0"].builder
    builder.update_build_arguments({"fold_weights": {"dgz_alignment": alignment}})
    # The case has no inverted fold norm. ``invert`` turns dgz.
    builder.fold.invert_norm = invert
    caplog.clear()
    with caplog.at_level(logging.WARNING):
        model.update(progressbar=False)
    assert builder.interpolator.latest_native_report["converged"]
    return np.array(builder.interpolator.c), caplog.text


def test_correct_alignment_inverts_target(caplog):
    """``dgz_alignment="correct"`` inverts the target when dgz is opposite to the normals.

    An inverted fold norm turns dgz. The corrected target turns the rows back, so one of
    the two norm directions gets the correction, and both give the same field.
    """
    plain, plain_log = _solve(caplog, "correct", False)
    inverted, inverted_log = _solve(caplog, "correct", True)
    message = "Auto-correcting fold_norm sign"
    assert (message in plain_log) != (message in inverted_log)
    scale = np.ptp(plain)
    np.testing.assert_allclose(inverted, plain, rtol=0, atol=1e-6 * scale)
    # Without the correction the two norm directions give different fields.
    kept, _ = _solve(caplog, "none", False)
    turned, _ = _solve(caplog, "none", True)
    assert np.abs(kept - turned).max() > 1e-2 * scale
