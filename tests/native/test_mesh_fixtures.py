"""Check that the mesh fixtures of the native PLI and P2 methods are current."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import numpy as np
import pytest

SCRIPT = (
    Path(__file__).resolve().parents[2]
    / "packages"
    / "loop_interpolation_core"
    / "fixtures"
    / "make_mesh_fixtures.py"
)
_spec = importlib.util.spec_from_file_location("make_mesh_fixtures", SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fixtures)


def _compare(new: object, old: object, where: str) -> None:
    """Compare a new fixture item with the item of the file.

    Parameters
    ----------
    new : object
        Item that the script makes now.
    old : object
        Item read from the JSON file.
    where : str
        Path of the item, for the error message.
    """
    if isinstance(new, dict):
        assert set(new) == set(old), where
        for key, value in new.items():
            _compare(value, old[key], f"{where}.{key}")
    elif isinstance(new, list):
        assert len(new) == len(old), where
        for i, value in enumerate(new):
            _compare(value, old[i], f"{where}[{i}]")
    elif isinstance(new, str):
        assert new == old, where
    else:
        new, old = np.asarray(new), np.asarray(old)
        assert new.shape == old.shape, where
        assert np.allclose(new, old, rtol=1e-12), where


@pytest.mark.parametrize("name", fixtures.NAMES + fixtures.FOLD_NAMES)
def test_mesh_fixture_is_current(name: str) -> None:
    """The file equals a new solve of the same problem."""
    old = json.loads((fixtures.OUT / f"{name}.json").read_text())
    _compare(fixtures.build(name), old, name)
