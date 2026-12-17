"""Tests for the two region bugs of the recipe loader (spec 026, T023)."""

import numpy as np

from LoopStructural.modelling.core._recipe_loader import _region
from LoopStructural.modelling.core._recipe_schema import RegionEntry
from LoopStructural.utils.regions import NegativeRegion, PositiveRegion, RegionEverywhere


class _Target:
    """A feature that keeps the regions that are added to it."""

    def __init__(self) -> None:
        self.regions = []

    def add_region(self, region: object) -> None:
        self.regions.append(region)


class _Source:
    """A feature with a value that is the height above z = 0."""

    name = "source"

    def evaluate_value(self, xyz: np.ndarray, **kwargs: object) -> np.ndarray:
        return np.asarray(xyz, dtype=float)[:, 2]


def test_region_entry_with_point_and_vector_evaluates() -> None:
    """A positive or negative entry with a point and a vector gives arrays.

    The loader must change the lists of the entry to float arrays. Before
    the fix, the evaluation failed on a list index.
    """
    xyz = np.array([[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]])
    expected = {"positive": [True, False], "negative": [False, True]}
    cls = {"positive": PositiveRegion, "negative": NegativeRegion}
    for kind in ("positive", "negative"):
        target = _Target()
        entry = RegionEntry(
            kind=kind, feature="source", vector=[0.0, 0.0, 1.0], point=[0.0, 0.0, 0.0]
        )
        model = {"source": _Source()}
        _region(model, target, entry)
        region = target.regions[0]
        assert isinstance(region, cls[kind])
        assert isinstance(region.point, np.ndarray)
        assert isinstance(region.vector, np.ndarray)
        assert region(xyz).tolist() == expected[kind]


def test_region_everywhere_without_feature() -> None:
    """``RegionEverywhere()`` needs no feature and keeps all points."""
    region = RegionEverywhere()
    assert region.feature is None
    assert region(np.zeros((4, 3))).tolist() == [True] * 4
