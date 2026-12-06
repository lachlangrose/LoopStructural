"""Built-in fold profiles and fitted parameters of the native build (D13, FR-006, FR-007, C-004)."""

from __future__ import annotations

import logging
from collections.abc import Callable
from typing import Any

import numpy as np
import pytest

from LoopStructural import GeologicalModel
from LoopStructural.modelling.features.fold.fold_function import (
    FourierSeriesFoldRotationAngleProfile,
    TrigoFoldRotationAngleProfile,
)
from tests.native_folds.test_fold_rows import _case, _compare, _frame_members

pytestmark = pytest.mark.usefixtures("native_fold_on")

BLOCK = "fold orientation"
PROFILES: dict[str, Callable[[], Any]] = {
    "fourier": lambda: FourierSeriesFoldRotationAngleProfile(c0=0.3, c1=0.2, c2=-0.1, w=800.0),
    "trigo": lambda: TrigoFoldRotationAngleProfile(
        origin=100.0, wavelength=900.0, inflectionpointangle_min=-0.4, inflectionpointangle_max=0.5
    ),
}


def _builder_with_profile(make: Callable[[], GeologicalModel], frame: str, feature: str, kind: str):
    """Return the model, the frame members and the builder with a set limb profile."""
    model = make()
    members = _frame_members(model, frame)
    builder = model[feature].builder
    builder.update_build_arguments({})
    # The profile is set, so that the build does not fit it.
    builder.fold.fold_limb_rotation = PROFILES[kind]()
    return model, members, builder


@pytest.mark.parametrize("kind", sorted(PROFILES))
def test_fold_orientation_block_equals_python(kind):
    """The native angle is the angle of the Python profile, so the blocks are equal (1e-10)."""
    from LoopStructural.modelling.core import _native_build, _native_model

    make, frame, feature = _case("an_fold", "s1", "s0")
    _, _, builder = _builder_with_profile(make, frame, feature, kind)
    setup, _, _ = builder.prepare_native_job(**builder.build_arguments)
    builder.interpolator.setup_interpolator(**setup)
    python = builder.interpolator.constraints

    model, members, builder = _builder_with_profile(make, frame, feature, kind)
    state = _native_model._sync(model, members)
    job = _native_build.make_job(model[feature], state, state.native.feature_count)
    native = state.native.mesh_rows(job, 1)
    assert BLOCK in native
    _compare({BLOCK: native[BLOCK]}, python)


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
