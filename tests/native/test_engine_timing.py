"""Time the Python object against the engine (SC-004) and measure pandas rows.

These tests run only when the environment variable `LOOP_TIMING` is `1`.
"""

from __future__ import annotations

import os
import resource
import subprocess
import time
import tracemalloc

import numpy as np
import pytest

from tests.native.engine_fixtures import ROOT, cli_binary, v3_recipe  # noqa: F401

pytestmark = pytest.mark.skipif(
    os.environ.get("LOOP_TIMING") != "1", reason="set LOOP_TIMING=1 to run the timing tests"
)

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

CELLS = 100
RUNS = 5
ROWS = 1_000_000
THROW = "an_fault_throw"


def _cell_centres(box: dict) -> np.ndarray:
    """Make the cell centres of a box, with x slowest.

    Parameters
    ----------
    box : dict
        The bounding box of the recipe, with `origin` and `maximum`.

    Returns
    -------
    numpy.ndarray, shape (CELLS**3, 3)
        The cell centres.
    """
    origin = np.asarray(box["origin"], dtype=float)
    step = (np.asarray(box["maximum"], dtype=float) - origin) / CELLS
    axes = [origin[a] + (np.arange(CELLS) + 0.5) * step[a] for a in range(3)]
    grid = np.meshgrid(*axes, indexing="ij")
    return np.stack([g.ravel() for g in grid], axis=1)


def test_sc004_python_evaluate_time(v3_recipe):  # noqa: F811
    recipe = v3_recipe(THROW)
    run = subprocess.run(
        [
            "cargo",
            "run",
            "--release",
            "-p",
            "loop-model-cli",
            "--example",
            "evaluate_timing",
            "--",
            str(recipe),
        ],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    printed = dict(line.split(maxsplit=1) for line in run.stdout.splitlines() if line.strip())
    feature = printed["feature"].strip()
    rust = float(printed["seconds"])

    model = lm.Model.from_file(recipe, solved_fields=False, threads=1)
    model.update()
    points = _cell_centres(model.recipe["model"]["bounding_box"])
    best = float("inf")
    for _ in range(RUNS):
        start = time.perf_counter()
        model.evaluate(feature, points)
        best = min(best, time.perf_counter() - start)
    print(f"evaluate '{feature}' on {len(points)} points: rust {rust:.4f} s, python {best:.4f} s")
    assert best <= 1.10 * rust + 0.005


def test_pandas_rows_measure(v3_recipe):  # noqa: F811
    pd = pytest.importorskip("pandas")
    recipe = v3_recipe(THROW)
    probe = lm.Model.from_file(recipe, solved_fields=False, threads=1)
    box = probe.recipe["model"]["bounding_box"]
    feature = next(f["name"] for f in probe.recipe["model"]["features"] if f.get("kind") != "fault")
    rng = np.random.default_rng(0)
    origin = np.asarray(box["origin"], dtype=float)
    size = np.asarray(box["maximum"], dtype=float) - origin
    xyz = origin + rng.random((ROWS, 3)) * size
    table = {
        "X": xyz[:, 0],
        "Y": xyz[:, 1],
        "Z": xyz[:, 2],
        "val": rng.random(ROWS),
        "feature_name": np.full(ROWS, feature, dtype=object),
        # The other columns of the version 3 table: the rows are value rows of the feature.
        "vx": np.full(ROWS, np.nan),
        "vy": np.full(ROWS, np.nan),
        "vz": np.full(ROWS, np.nan),
        "vector_type": np.full(ROWS, None, dtype=object),
        "unit": np.full(ROWS, None, dtype=object),
        "kind": np.full(ROWS, None, dtype=object),
    }
    frame = pd.DataFrame(table)
    for label, rows in (("dict of arrays", table), ("pandas table", frame)):
        model = lm.Model.from_file(recipe, solved_fields=False, threads=1)
        rss_before = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        tracemalloc.start()
        start = time.perf_counter()
        model.edit("data", add=rows)
        seconds = time.perf_counter() - start
        _, peak = tracemalloc.get_traced_memory()
        tracemalloc.stop()
        rss_after = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
        # ru_maxrss is in bytes on macOS and in kilobytes on Linux. It is the high-water mark of
        # the process, so the growth includes the Rust copy of the rows (the Python peak does not).
        scale = 1 if os.uname().sysname == "Darwin" else 1024
        growth = (rss_after - rss_before) * scale
        print(
            f"edit of {ROWS} rows, {label}: {seconds:.3f} s, "
            f"Python allocation peak {peak / 1e6:.1f} MB, "
            f"process high-water growth {growth / 1e6:.1f} MB"
        )
