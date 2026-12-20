"""Direct solver and ridge of a fold frame: ``solver="lu"`` is native, ``"lsmr"`` is not (C-005, OP2)."""

from __future__ import annotations

import logging

import pytest

from tests.model_golden.compare import compare_engines

pytestmark = pytest.mark.usefixtures("native_fold_on")


def test_lu_damp_frame_is_native_with_ridge(case_model):
    """The ``s2`` frame with ``solver="lu", damp=True`` gets the ridge factor 1e-8."""
    from LoopStructural.modelling.core import _native_build

    model = case_model("ex_fold_2_refolded_folds", True)
    frame = model["s2"]
    frame.builder.update_build_arguments({"solver": "lu", "damp": True})
    jobs = _native_build.make_frame_jobs(frame, None, [0, 1, 2])
    assert len(jobs) == 3
    assert jobs[0]["inputs"]["ridge_factor"] == 1e-8


def test_lu_damp_passes_re_solve():
    """The refolded case, with the ``lu`` frame, passes the re-solve tier."""
    report = compare_engines(
        "python-fold-build",
        "native-fold-build",
        tier="re-solve",
        cases=["ex_fold_2_refolded_folds"],
    )
    assert report.passed, report.summary()


def test_lsmr_uses_python_build(case_model, caplog):
    """``solver="lsmr"`` logs "uses the Python build" with ``solver``."""
    model = case_model("an_fold", True)
    model["s1"].builder.update_build_arguments({"solver": "lsmr"})
    with caplog.at_level(logging.WARNING):
        model.update()
    assert any(
        "uses the Python build" in r.getMessage() and "solver" in r.getMessage()
        for r in caplog.records
    )
