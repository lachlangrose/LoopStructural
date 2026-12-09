"""Check the foliation build against Python: the reference jobs and the saved models."""

from __future__ import annotations

import importlib.util
import json
import math
from pathlib import Path

import pytest

for _package in ("loop_common_core", "loop_interpolation_core", "loop_model_core"):
    pytest.importorskip(_package)

SCRIPT = Path(__file__).resolve().parent / "make_instruction_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_instruction_fixtures", SCRIPT)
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
        assert math.isclose(new, old, rel_tol=1e-12, abs_tol=1e-12), where
    else:
        assert new == old, where


def test_there_is_one_file_for_each_name() -> None:
    """The folder has the file of each name.

    The folder can also have files that another script writes.
    """
    assert len(fixtures.CASES) == 6
    assert {f"{name}.json" for name in fixtures.NAMES} <= {p.name for p in fixtures.OUT.iterdir()}


@pytest.mark.parametrize("name", fixtures.NAMES)
def test_instruction_fixture_is_current(name: str) -> None:
    """The file equals a new file of the same name.

    Parameters
    ----------
    name : str
        A case name, ``<case>__<feature>`` or ``rotated_box``.
    """
    new = json.loads(json.dumps(fixtures.build(name), allow_nan=False))
    old = json.loads((fixtures.OUT / f"{name}.json").read_text(encoding="utf-8"))
    _compare(new, old, name)
