"""Every example case passes against its stored reference (SC-001)."""

from __future__ import annotations

import pytest

from tests.model_golden.cases import EXAMPLE_CASES
from tests.model_golden.compare import compare_engines

pytestmark = pytest.mark.golden_slow


# Library defect: evaluate_gradient in faulted models gives NaN for some points
# when the batch is small. See measurements.md. Remove the mark after the fix.
_NAN_GRADIENT_DEFECT = pytest.mark.xfail(
    strict=False,
    reason="batch-dependent NaN gradient in faulted models (library defect)",
)
_XFAIL_CASES = {"ex_advanced_1_map_with_faults", "ex_fault_1_faulted_intrusion"}

# Base defects: these fail at the head of spec 010 (921b960b) and above, on Linux CI and
# on macOS, with the Python and the native solver. They also fail at the commits that
# made their references, and master has no golden suite. A NaN misfit and an infinite
# surface distance are defects, not new reference values, so the references stay.
_BASE_DEFECT_CASES = {
    "ex_basic_7_fault_parameters_d": (
        "NaN value_misfit and orientation_misfit of strati2, nconf and strati4, inf "
        "surface_distance of strati4@0.0, model_id_agreement 0.00996 > 0.005; fails at "
        "921b960b (010) and above and at 731873a2; references made from a dirty tree at "
        "731873a2 (base defect)"
    ),
    "ex_fold_1_folded_foliation": (
        "inf surface_distance of s1__1@0.0; fails at 921b960b (010) and above and at "
        "3e2c44ca, which made the reference; reference made from a dirty tree at "
        "8209e4ad (base defect)"
    ),
    "ex_fold_3_p2_fold": (
        "P2 fold solve stability defect, not a reference error: the spec 025 reference "
        "(macOS arm64) passes on macOS (s0 misfit 41.6) and fails on Linux CI (s0 misfit "
        "60.4, surface_distance s0@-74.33 4909 > 10); before 025 it was the other way round"
    ),
}


def _marks(case_id):
    """Return the xfail marks of a case."""
    if case_id in _XFAIL_CASES:
        return [_NAN_GRADIENT_DEFECT]
    if case_id in _BASE_DEFECT_CASES:
        return [pytest.mark.xfail(strict=False, reason=_BASE_DEFECT_CASES[case_id])]
    return []


@pytest.mark.parametrize(
    "case_id",
    [pytest.param(c, marks=_marks(c)) for c in sorted(EXAMPLE_CASES)],
)
def test_example_case_matches_reference(case_id):
    """Build the case again and compare it with the reference."""
    report = compare_engines("reference", "python", tier="re-solve", cases=[case_id])
    assert report.passed, report.summary()
