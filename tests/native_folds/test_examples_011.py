"""The native fold build does not fall back to Python for the examples (SC-004)."""

from __future__ import annotations

import logging

import pytest

from LoopStructural.modelling.core import _native_build
from tests.model_golden.cases import get_case, load_stage
from tests.model_golden.engines import get_engine

pytestmark = [pytest.mark.golden_slow, pytest.mark.usefixtures("native_fold_on")]

_DIRECTORIES = ("examples/v1/1_basic/", "examples/v1/2_fold/", "examples/v1/3_fault/")
_EXAMPLE_IDS = [
    case_id
    for case_id in load_stage("011").cases
    if case_id.startswith("ex_") and get_case(case_id).source.startswith(_DIRECTORIES)
]


@pytest.mark.parametrize("case_id", _EXAMPLE_IDS)
def test_example_has_no_python_build(case_id: str, caplog: pytest.LogCaptureFixture) -> None:
    """Build the example with the native engine. No feature logs a Python build."""
    _native_build._LOGGED.clear()  # the log is one line for each feature and setting
    with caplog.at_level(logging.WARNING):
        get_engine("native-fold-build").build(get_case(case_id).recipe_path, False)
    assert not [r.getMessage() for r in caplog.records if "uses the Python build" in r.getMessage()]
