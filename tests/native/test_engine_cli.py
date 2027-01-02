"""Test the command `loop-model` of the Python package (story 5, SC-007, SC-014, SC-016)."""

from __future__ import annotations

import json
import shutil
import signal
import subprocess
import sys
import sysconfig
from pathlib import Path

import numpy as np
import pytest

from tests.native.engine_fixtures import cli_binary, v3_recipe  # noqa: F401

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

# The folder with the commands of the Python environment that runs the tests.
SCRIPTS = sysconfig.get_path("scripts")

THROW = "an_fault_throw"
UNCONFORMITIES = "ex_basic_6_unconformities_and_faults"


def _command() -> str:
    """Return the path of the command `loop-model` of the environment that runs the tests."""
    found = shutil.which("loop-model", path=SCRIPTS)
    assert found is not None, f"the wheel does not put loop-model in {SCRIPTS}"
    return found


def _points(model: lm.Model, count: int, seed: int = 0) -> np.ndarray:
    """Make points inside the bounding box of a model.

    Parameters
    ----------
    model : loop_model_core.Model
        The model.
    count : int
        The number of points.
    seed : int
        The seed of the random generator.

    Returns
    -------
    numpy.ndarray, shape (count, 3)
        Points that are at least 1 percent of the box inside the box.
    """
    box = model.recipe["model"]["bounding_box"]
    low = np.array(box["origin"], dtype=float)
    size = np.array(box["maximum"], dtype=float) - low
    unit = np.random.default_rng(seed).random((count, 3))
    return low + size * (0.01 + 0.98 * unit)


def _evaluate(program: str, recipe: Path, points: Path, out: Path, what: str) -> None:
    """Run `loop-model evaluate` with one thread."""
    subprocess.run(
        [
            program,
            "evaluate",
            str(recipe),
            "--points",
            str(points),
            "--out",
            str(out),
            "--what",
            what,
            "--threads",
            "1",
        ],
        check=True,
        capture_output=True,
    )


def test_the_wheel_puts_loop_model_on_the_path():
    command = _command()
    assert Path(command).parent == Path(SCRIPTS)
    run = subprocess.run([command, "--help"], check=False, capture_output=True, text=True)
    assert run.returncode == 0, run.stderr
    assert "evaluate" in run.stdout


def test_sc014_evaluate_equals_the_object(v3_recipe, tmp_path):  # noqa: F811
    recipe = v3_recipe(THROW)
    model = lm.Model.from_file(recipe, threads=1)
    model.update()
    points = _points(model, 200)
    expected = model.evaluate("strati", points)
    points_npy = tmp_path / "points.npy"
    np.save(points_npy, points)
    points_csv = tmp_path / "points.csv"
    np.savetxt(points_csv, points, delimiter=",", header="X,Y,Z", comments="", fmt="%.17g")

    out_npy = tmp_path / "values.npy"
    _evaluate(_command(), recipe, points_npy, out_npy, "value:strati")
    assert np.array_equal(np.load(out_npy), expected, equal_nan=True)

    out_csv = tmp_path / "values.csv"
    _evaluate(_command(), recipe, points_csv, out_csv, "value:strati")
    rows = out_csv.read_text().splitlines()[1:]
    from_csv = np.array([float(row.rsplit(",", 1)[1]) for row in rows])
    assert np.array_equal(from_csv, expected, equal_nan=True)


@pytest.mark.parametrize("program", ["python", "binary"])
def test_sc007_cli_fields_agree_with_the_object(
    program, cli_binary, v3_recipe, tmp_path  # noqa: F811
):
    command = _command() if program == "python" else str(cli_binary)
    for case in (THROW, UNCONFORMITIES):
        recipe = v3_recipe(case)
        out = tmp_path / case
        run = subprocess.run(
            [command, "build", str(recipe), "--out", str(out)],
            check=False,
            capture_output=True,
            text=True,
        )
        assert run.returncode == 0, run.stderr

        saved = lm.Model.from_file(out / f"{case}.yaml")
        assert saved.stale == []
        model = lm.Model.from_file(recipe)
        built = model.update()["built"]
        faults = [f["name"] for f in model.recipe["model"]["features"] if f["kind"] == "fault"]
        foliations = [name for name in built if name not in faults]
        assert foliations
        box = model.recipe["model"]["bounding_box"]
        side = max(np.array(box["maximum"]) - np.array(box["origin"]))
        points = _points(model, 1000)
        for name in foliations:
            difference = np.abs(saved.evaluate(name, points) - model.evaluate(name, points))
            assert np.nanmax(difference) <= 1e-8 * side, (case, name)


@pytest.mark.skipif(sys.platform == "win32", reason="SIGINT handling differs on Windows")
def test_interrupt_of_the_python_command_gives_130(v3_recipe, tmp_path):  # noqa: F811
    recipe = v3_recipe("ex_advanced_1_map_with_faults")
    out = tmp_path / "out"
    process = subprocess.Popen(
        [_command(), "build", str(recipe), "--out", str(out), "--progress"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        assert process.stderr is not None
        for line in process.stderr:
            if line.startswith("start"):
                break
        process.send_signal(signal.SIGINT)
        process.wait(timeout=120)
    finally:
        if process.poll() is None:
            process.kill()
            process.wait()
    assert process.returncode == 130
    assert not out.exists()
    assert list(tmp_path.glob("out.*")) == []


def test_the_python_command_and_the_binary_give_the_same_summary(
    cli_binary, v3_recipe, tmp_path  # noqa: F811
):
    recipe = v3_recipe(THROW)
    summaries = []
    for name, program in (("python", _command()), ("binary", str(cli_binary))):
        run = subprocess.run(
            [program, "build", str(recipe), "--out", str(tmp_path / name), "--json"],
            check=False,
            capture_output=True,
            text=True,
        )
        assert run.returncode == 0, run.stderr
        summaries.append(json.loads(run.stdout))
    assert summaries[0]["built"] == summaries[1]["built"]
    assert summaries[0]["blocked"] == summaries[1]["blocked"]
    assert summaries[0]["built"]
