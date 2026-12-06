"""Tests for the ``loop_common`` shim and the ``LoopStructural.common`` paths."""

import importlib
import subprocess
import sys
import warnings
from pathlib import Path
from typing import List

import pytest

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "packages/loop_common/src/"


def _old_modules() -> List[str]:
    """Return the dotted names of the old ``loop_common`` modules.

    Returns
    -------
    list of str
        One name for each tracked file of ``packages/loop_common/src``.
    """
    out = subprocess.run(
        ["git", "ls-files", "packages/loop_common/src"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    names = []
    for path in out:
        if not path.endswith(".py"):
            continue
        parts = path[len(PREFIX) : -len(".py")].split("/")
        if parts[-1] == "__init__":
            parts = parts[:-1]
        names.append(".".join(parts))
    return sorted(names)


def _public(module) -> set:
    """Return the public names of a module (``__all__`` or no leading underscore)."""
    names = getattr(module, "__all__", None)
    if names is None:
        names = [n for n in vars(module) if not n.startswith("_")]
    return set(names)


def _clean_modules() -> None:
    """Remove the old and new common modules from ``sys.modules``."""
    for name in list(sys.modules):
        if name.split(".")[0] == "loop_common" or name.startswith("LoopStructural.common"):
            del sys.modules[name]


@pytest.mark.parametrize("old", _old_modules())
def test_old_path_warns_and_matches_new(old: str) -> None:
    """The old path warns, and has the same public names as the new path."""
    new = "LoopStructural.common" + old[len("loop_common") :]
    if old == "loop_common._shim":
        pytest.skip("helper module has no new counterpart")
    _clean_modules()
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        old_module = importlib.import_module(old)
    new_module = importlib.import_module(new)
    names = _public(new_module)
    if not names:
        pytest.skip("module has no public name")
    message = f"{old} moved to {new}; the old path is removed in 3.0"
    texts = [str(w.message) for w in caught if w.category is DeprecationWarning]
    assert message in texts
    assert _public(old_module) == names


def test_bounding_box_is_same_object() -> None:
    """The old ``BoundingBox`` is the new ``BoundingBox``."""
    _clean_modules()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        old = importlib.import_module("loop_common.geometry")
    new = importlib.import_module("LoopStructural.common.geometry")
    assert old.BoundingBox is new.BoundingBox
