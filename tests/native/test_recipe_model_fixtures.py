"""Check the Rust recipe model against Python: the fixtures and the saved recipes."""

from __future__ import annotations

import importlib.util
import json
import math
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parent / "make_recipe_model_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_recipe_model_fixtures", SCRIPT)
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
        assert isinstance(old, dict) and set(new) == set(old), where
        for key, value in new.items():
            _compare(value, old[key], f"{where}.{key}")
    elif isinstance(new, list):
        assert isinstance(old, list) and len(new) == len(old), where
        for i, value in enumerate(new):
            _compare(value, old[i], f"{where}[{i}]")
    elif isinstance(new, float):
        assert isinstance(old, (int, float)), where
        assert math.isclose(new, old, rel_tol=1e-12), where
    else:
        assert new == old, where


def test_there_is_one_file_for_each_case() -> None:
    """The folder has the file of each case and no other file."""
    assert fixtures.NAMES
    assert sorted(p.name for p in fixtures.OUT.iterdir()) == [
        f"{name}.json" for name in fixtures.NAMES
    ]


@pytest.mark.parametrize("name", fixtures.NAMES)
def test_recipe_model_fixture_is_current(name: str, tmp_path: Path) -> None:
    """The file equals a new file of the same case."""
    new = tmp_path / f"{name}.json"
    new.write_text(json.dumps(fixtures.build(name), allow_nan=False), encoding="utf-8")
    old = (fixtures.OUT / f"{name}.json").read_text(encoding="utf-8")
    _compare(json.loads(new.read_text(encoding="utf-8")), json.loads(old), name)
