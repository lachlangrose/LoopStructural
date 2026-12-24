"""Compare the v2 example twins with the golden references (spec 031, SC-001, D14)."""

from __future__ import annotations

import runpy
import warnings
from pathlib import Path
from typing import Any

import matplotlib.pyplot as plt
import pytest
import pyvista as pv

pytest.importorskip("loop_model_core")

from loop_model_core import RecipeBuilder

from tests.model_golden.cases import EXAMPLE_CASES, get_case
from tests.native.builder_golden import compare_to_reference

pytestmark = pytest.mark.golden_slow

ROOT = Path(__file__).resolve().parents[2]

# Cases that the id check does not cover.
_NO_IDS = {
    # OP6: the nconf feature gets one unit, so the ids differ by design.
    "ex_basic_6_unconformities_and_faults",
    "ex_basic_7_fault_parameters_a",
    "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c",
    "ex_basic_7_fault_parameters_d",
    # The reference ids are -1 in all cells, and the converted v3 recipe gives the
    # same id disagreement (plan build notes).
    "ex_basic_5_using_stratigraphic_column",
}
# Cases with no twin.
_NO_TWIN = {"ex_fault_4_minor_axis_3", "ex_fault_4_minor_axis_6"}
# Engine gaps: the converted v3 recipe loaded directly fails the same compare.
_XFAIL = {
    "ex_fold_3_p2_fold": "engine gap: surface distances of s0 are 2108 to 4908; "
    "the converted v3 recipe fails the same compare",
    "ex_advanced_1_map_with_faults": "engine gap: ids 0.0064, surface distances 33 to 41 "
    "(limit 32.4) and displacements 35.7 and 37.6 (limit 32.4); the converted v3 "
    "recipe fails the same compare",
}

_RESULTS: dict[Path, dict[str, Any]] = {}


def _twin_path(case_id: str) -> Path:
    """Return the path of the v2 twin of a case."""
    return ROOT / get_case(case_id).source.replace("examples/v1/", "examples/v2/")


def _models(path: Path, monkeypatch: pytest.MonkeyPatch, work: Path) -> dict[str, Any]:
    """Run a twin script once and return its ``golden_models``."""
    if path not in _RESULTS:
        monkeypatch.setenv("MPLBACKEND", "Agg")
        monkeypatch.setenv("PYVISTA_OFF_SCREEN", "true")
        # matplotlib can have chosen its backend before this test.
        plt.switch_backend("Agg")
        # pyvista reads the variable at import, which can be before this test.
        monkeypatch.setattr(pv, "OFF_SCREEN", True)
        # The test compares models, not pictures. A runner with no display and no
        # OSMesa VTK crashes in the render of show(), so show() only closes the plotter.
        monkeypatch.setattr(pv.Plotter, "show", lambda self, *args, **kwargs: self.close())
        monkeypatch.chdir(work)
        # The references use the old frame model. The examples do not change.
        to_dict = RecipeBuilder.to_dict

        def scalar_to_dict(self: RecipeBuilder) -> dict[str, Any]:
            recipe = to_dict(self)
            recipe["model"]["frame_model"] = "scalar"
            return recipe

        monkeypatch.setattr(RecipeBuilder, "to_dict", scalar_to_dict)
        try:
            _RESULTS[path] = runpy.run_path(str(path))["golden_models"]
        finally:
            plt.close("all")
    return _RESULTS[path]


def _params() -> list[Any]:
    """Return one parameter for each case with a twin."""
    params: list[Any] = []
    for case_id in EXAMPLE_CASES:
        if case_id in _NO_TWIN:
            continue
        marks = (
            [pytest.mark.xfail(strict=True, reason=_XFAIL[case_id])] if case_id in _XFAIL else []
        )
        params.append(pytest.param(case_id, marks=marks, id=case_id))
    return params


@pytest.mark.parametrize("case_id", _params())
def test_twin_matches_reference(
    case_id: str, monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """The model of the twin agrees with the golden reference of the case."""
    model = _models(_twin_path(case_id), monkeypatch, tmp_path)[case_id]
    with warnings.catch_warnings():
        warnings.filterwarnings("ignore", message=".*skipped surfaces.*", category=UserWarning)
        failures = compare_to_reference(model, case_id, ids=case_id not in _NO_IDS)
    assert failures == [], failures
