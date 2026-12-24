"""Shared fixtures of the tests of the engine model object and the command line."""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
CASES = ROOT / "tests" / "model_golden" / "cases"


@pytest.fixture(scope="session")
def cli_binary() -> Path:
    """Build the binary `loop-model` once and return its path.

    Returns
    -------
    pathlib.Path
        The file `target/release/loop-model` of the repository.
    """
    if shutil.which("cargo") is None:
        pytest.skip("cargo is not installed")
    subprocess.run(
        ["cargo", "build", "--release", "-p", "loop-model-cli"],
        cwd=ROOT,
        check=True,
        capture_output=True,
    )
    return ROOT / "target" / "release" / "loop-model"


@pytest.fixture(scope="session")
def v3_recipe(cli_binary, tmp_path_factory):
    """Give a function that converts a golden case to a recipe of version 3.

    Parameters
    ----------
    cli_binary : pathlib.Path
        The binary `loop-model`.
    tmp_path_factory : pytest.TempPathFactory
        The maker of the session folders.

    Returns
    -------
    callable
        `v3_recipe(case)` returns the path of the converted recipe. Each case has its own
        folder, because the conversion copies the data file next to the recipe.
    """
    made = {}

    def make(case: str) -> Path:
        if case not in made:
            folder = tmp_path_factory.mktemp(case)
            target = folder / f"{case}.yaml"
            subprocess.run(
                [
                    str(cli_binary),
                    "convert",
                    str(CASES / case / "recipe.yaml"),
                    str(target),
                    "--accept-differences",
                ],
                check=True,
                capture_output=True,
            )
            # These tests use the old frame model.
            text = target.read_bytes()
            assert b"\nmodel:\n" in text
            target.write_bytes(text.replace(b"\nmodel:\n", b"\nmodel:\n  frame_model: scalar\n", 1))
            made[case] = target
        return made[case]

    return make
