"""An unconformity region grid of a NativeModel needs 'values'."""

import pytest

loop_model_core = pytest.importorskip("loop_model_core")

from .test_native_model_class import _grid, _spec

pytestmark = pytest.mark.skipif(
    not hasattr(loop_model_core, "NativeModel"), reason="requires the former NativeModel binding"
)


def test_feature_region_grid_without_values_raises():
    spec = _spec()
    grid = _grid(7)
    del grid["values"]
    spec["features"][0]["regions"] = [
        {"kind": "unconformity", "field": grid, "faults": [], "value": 0.0, "sign": True}
    ]
    with pytest.raises(ValueError, match="values"):
        loop_model_core.NativeModel(spec)
