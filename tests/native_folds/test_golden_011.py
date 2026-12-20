"""Golden gates of the native fold and mesh build (SC-001)."""

from __future__ import annotations

import pytest

from tests.model_golden.compare import compare_engines

pytestmark = [pytest.mark.golden_slow, pytest.mark.usefixtures("native_fold_on")]


def test_stage_011_re_solve() -> None:
    """The native build passes the re-solve tier for all cases of stage 011."""
    report = compare_engines("python-fold-build", "native-fold-build", tier="re-solve", stage="011")
    assert report.passed, report.summary()
    analytic = [r for r in report.records if r.case == "an_fold" and r.measure == "analytic"]
    assert analytic, "no analytic record for an_fold"
    assert all(r.status == "pass" for r in analytic), report.summary()


def test_stage_011_same_field() -> None:
    """The native build passes the same-field tier for all cases of stage 011."""
    report = compare_engines(
        "python-fold-build", "native-fold-build", tier="same-field", stage="011"
    )
    assert report.passed, report.summary()
