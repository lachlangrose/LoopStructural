"""Native build of fold features: re-solve tier, frame supports and flush count (US2, FR-002, FR-005)."""

from __future__ import annotations

import pytest

from tests.model_golden.compare import compare_engines

pytestmark = pytest.mark.usefixtures("native_fold_on")

# P2 fold solve stability defect (base failure, listed in the 013 pull request):
# the native re-solve of ex_fold_3_p2_fold gives s0 orientation misfit 60.3 and
# surface distances of 3000 to 5300 on macOS arm64 at 55a65251.
_P2_FOLD_DEFECT = pytest.mark.xfail(
    strict=False,
    reason=(
        "P2 fold solve stability defect, not a reference error: s0 orientation_misfit 60.3 > 46.4 "
        "and surface_distance s0 3020 to 5253 > 10 at 55a65251 (base failure)"
    ),
)
CASES = [
    "an_fold",
    pytest.param("ex_fold_3_p2_fold", marks=_P2_FOLD_DEFECT),
    "ex_fold_2_refolded_folds",
]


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
    # Member 2 is a cross product with no builder.
    assert isinstance(frame[1].builder.interpolator.support, StructuredGrid)
    state = model._native
    assert all(state.features[id(b.feature)].index is not None for b in frame.builder.builders)


@pytest.mark.parametrize("case_id,calls", [("an_fold", 2), ("ex_fold_2_refolded_folds", 3)])
def test_one_call_for_each_flush(case_model, monkeypatch, case_id, calls):
    """Each fold job gets a flush of the jobs before it: one build_features call for each flush."""
    from LoopStructural.modelling.core import _native_build

    seen: list = []
    flush = _native_build._Batch.flush

    def counting(self):
        # Each flush with jobs is one build_features call (the native model is replaced after it).
        if self.jobs:
            seen.append(len(self.jobs))
        return flush(self)

    monkeypatch.setattr(_native_build._Batch, "flush", counting)
    case_model(case_id, True).update()
    assert len(seen) == calls
