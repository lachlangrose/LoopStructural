"""Fitted parameters of the fold profiles of the native build (D13, FR-006, FR-007, C-004)."""

from __future__ import annotations

import logging
from collections.abc import Callable

import numpy as np
import pytest

from LoopStructural import GeologicalModel

pytestmark = pytest.mark.usefixtures("native_fold_on")


def _fitted(model: GeologicalModel, names: list[tuple[str, Callable]]) -> dict[str, dict]:
    """Return the fitted parameters and the svariogram data of the profiles of a built model."""
    out = {}
    for name, get_builder in names:
        fold = get_builder(model).fold
        for profile_name in ("fold_limb_rotation", "fold_axis_rotation"):
            profile = getattr(fold, profile_name)
            if profile is None:
                continue
            out[f"{name}.{profile_name}"] = {
                "params": dict(profile.params),
                "x": np.asarray(profile.svario.xdata),
                "y": np.asarray(profile.svario.ydata),
            }
    return out


@pytest.mark.parametrize(
    "case_id, names",
    [
        ("an_fold", [("s0", lambda m: m["s0"].builder)]),
        (
            "ex_fold_2_refolded_folds",
            [("s1", lambda m: m["s1"][0].builder), ("s0", lambda m: m["s0"].builder)],
        ),
    ],
    ids=["an_fold", "refolded"],
)
def test_fitted_parameters_equal_python(case_model, case_id, names):
    """Params and svariogram data are equal with the native model on and off, and readable."""
    results = {}
    for native in (False, True):
        model = case_model(case_id, native)
        model.update(progressbar=False)
        results[native] = _fitted(model, names)
    assert results[True]
    assert results[True].keys() == results[False].keys()
    # The native frame solve stops on `tol` only, so the frame values differ by ~1e-6 (C-004:
    # equal parameters are not a gate). The tolerance is the solver tolerance, not 1e-9.
    for key, python in results[False].items():
        native = results[True][key]
        assert native["params"].keys() == python["params"].keys()
        for param, value in python["params"].items():
            np.testing.assert_allclose(native["params"][param], value, rtol=1e-5, atol=1e-4)
        # The svariogram data are the frame coordinate and the angle of the fold data.
        np.testing.assert_allclose(native["x"], python["x"], rtol=1e-5, atol=1e-4)
        np.testing.assert_allclose(native["y"], python["y"], rtol=1e-5, atol=1e-4)


def _outcome(case_model, native: bool, caplog) -> tuple[str, list[str]]:
    """Build a folded feature with 2 data points. Return the error text and the warnings."""
    model = case_model("an_fold", native)
    builder = model["s0"].builder
    builder.data = builder.data.iloc[:2]
    caplog.clear()
    error = ""
    with caplog.at_level(logging.WARNING):
        try:
            model.update(progressbar=False)
        # The type and the text must equal the Python build.
        except (ValueError, RuntimeError, NotImplementedError) as exc:
            error = f"{type(exc).__name__}: {exc}"
    warnings = [r.getMessage() for r in caplog.records if r.levelno >= logging.WARNING]
    return error, warnings


def test_two_data_points_same_error_or_warning(case_model, caplog):
    """A folded feature with 2 data points gives the Python error or warning."""
    python = _outcome(case_model, False, caplog)
    native = _outcome(case_model, True, caplog)
    assert native[0] == python[0]
    # The native build may add its own log lines. The Python lines must be there.
    for line in python[1]:
        assert line in native[1]
