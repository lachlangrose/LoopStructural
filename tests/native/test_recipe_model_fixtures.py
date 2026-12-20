"""Check the Rust recipe model against Python: the fixtures and the saved recipes."""

from __future__ import annotations

import importlib.util
import json
import math
import shutil
import subprocess
from pathlib import Path

import pytest

from LoopStructural import GeologicalModel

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


@pytest.fixture(scope="module")
def resave_recipe() -> str:
    """Build the Rust example ``resave_recipe`` one time.

    The test skips only if cargo is not on the PATH.

    Returns
    -------
    str
        Path of the program.
    """
    cargo = shutil.which("cargo")
    if cargo is None:
        pytest.skip("cargo is not on the PATH")
    command = [cargo, "build", "--release", "-p", "loop-model-core"]
    command += ["--example", "resave_recipe", "--message-format=json-render-diagnostics"]
    done = subprocess.run(command, cwd=fixtures.ROOT, stdout=subprocess.PIPE, text=True, check=True)
    messages = (json.loads(line) for line in done.stdout.splitlines())
    return next(
        m["executable"]
        for m in messages
        if m["reason"] == "compiler-artifact" and m["target"]["name"] == "resave_recipe"
    )


@pytest.mark.parametrize("name", fixtures.NAMES)
def test_python_loads_the_saved_recipe(name: str, resave_recipe: str, tmp_path: Path) -> None:
    """Python loads the recipe that the Rust engine saves (SC-002).

    Parameters
    ----------
    name : str
        Name of the case folder.
    resave_recipe : str
        Path of the program that loads and saves a recipe.
    tmp_path : pathlib.Path
        The folder of the saved files.
    """
    saved = tmp_path / "recipe.yaml"
    subprocess.run([resave_recipe, fixtures.CASES / name / "recipe.yaml", saved], check=True)
    GeologicalModel.load_recipe(saved, solved_fields=False)
