"""Run the v2 example of a sill intrusion (spec 032, FR-016)."""

from __future__ import annotations

import runpy
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
import pytest
import pyvista as pv

# The test needs the engine package; without it the test skips.
pytest.importorskip("loop_model_core")

ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = ROOT / "examples" / "v2" / "4_advanced" / "plot_5_sill_intrusion.py"
CASE = "ex_advanced_5_sill_intrusion"
SILL_ID = 3


def test_sill_example_builds_the_sill(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    """The example runs, and the built model has the sill unit at the sill centre."""
    monkeypatch.setenv("MPLBACKEND", "Agg")
    monkeypatch.setenv("PYVISTA_OFF_SCREEN", "true")
    plt.switch_backend("Agg")
    monkeypatch.setattr(pv, "OFF_SCREEN", True)
    # The test checks the model, not the pictures: show() only closes the plotter.
    monkeypatch.setattr(pv.Plotter, "show", lambda self, *args, **kwargs: self.close())
    monkeypatch.chdir(tmp_path)
    try:
        namespace = runpy.run_path(str(EXAMPLE))
    finally:
        plt.close("all")
    model = namespace["golden_models"][CASE]
    centre = np.array([namespace["centre"]])
    assert model.evaluate("tabular_intrusion_feature", centre)[0] < 0
    assert model.unit_ids(centre)[0] == SILL_ID
    # The model makes the surface of the sill, and the sill feature is near
    # zero on the contact rows (the roof and the floor).
    surfaces = {s["name"]: s for s in model.stratigraphic_surfaces()["surfaces"]}
    assert len(surfaces["tabular_intrusion"]["triangles"]) > 0
    xyz = namespace["xyz"]
    assert np.abs(model.evaluate("tabular_intrusion_feature", xyz)).mean() < 0.1
