"""Native build of fold features: re-solve tier, frame supports and flush count (US2, FR-002, FR-005)."""

from __future__ import annotations

import pytest

from tests.model_golden.compare import compare_engines

pytestmark = pytest.mark.usefixtures("native_fold_on")

CASES = ["an_fold", "ex_fold_3_p2_fold", "ex_fold_2_refolded_folds"]


class _CountingNative:
    """Proxy of a NativeModel that counts build_features calls."""

    def __init__(self, native, calls):
        self._native = native
        self._calls = calls

    def __getattr__(self, name):
        return getattr(self._native, name)

    def build_features(self, *args, **kwargs):
        """Count the call and run the real build."""
        self._calls.append(args)
        return self._native.build_features(*args, **kwargs)


@pytest.mark.parametrize("case_id", CASES)
def test_native_fold_build_passes_re_solve(case_id):
    """The native fold build passes the re-solve tier against the Python build."""
    report = compare_engines(
        "python-fold-build", "native-fold-build", tier="re-solve", cases=[case_id]
    )
    assert report.passed, report.summary()


def test_folded_frame_supports(case_model):
    """Member 0 of a folded fold frame is on a mesh (TetraField); members 1 and 2 are on the grid."""
    from loop_interpolation import StructuredGrid

    model = case_model("ex_fold_2_refolded_folds", True)
    model.update()
    frame = model["s1"]
    assert not isinstance(frame[0].builder.interpolator.support, StructuredGrid)
    for member in (frame[1], frame[2]):
        assert isinstance(member.builder.interpolator.support, StructuredGrid)
    state = model._native
    assert all(state.features[id(frame[i])].index is not None for i in range(3))


@pytest.mark.parametrize("case_id,calls", [("an_fold", 2), ("ex_fold_2_refolded_folds", 3)])
def test_one_call_for_each_flush(case_model, monkeypatch, case_id, calls):
    """Each fold job gets a flush of the jobs before it: one build_features call for each flush."""
    from LoopStructural.modelling.core import _native_model

    seen: list = []
    make = _native_model._make_native
    monkeypatch.setattr(
        _native_model, "_make_native", lambda *a, **k: _CountingNative(make(*a, **k), seen)
    )
    case_model(case_id, True).update()
    assert len(seen) == calls
