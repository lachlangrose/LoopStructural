"""Measure the Python element lookup, to compare it with the native mesh.

The tool times three things and writes them to a JSON file:

* the build of ``UnStructuredTetMesh`` for a split grid of 992 250 elements,
* ``UnStructuredTetMesh.evaluate_shape`` for 500 000 points on the stand-in
  fixture mesh (``packages/loop_common/tests/*.txt``),
* ``TetMesh.get_element_for_location`` for 500 000 points on the split grid.

Each time is the median of three runs.

Usage::

    python measure_lookup_baseline.py <output json>
"""

import json
import platform
import sys
import time
from pathlib import Path
from typing import Callable, Tuple

import numpy as np
from loop_common.supports import TetMesh, UnStructuredTetMesh

N_POINTS = 500_000
RUNS = 3
SEED = 14
CELLS = [63, 63, 50]
FIXTURE_DIR = Path(__file__).resolve().parents[2] / "loop_common" / "tests"


def _cpu() -> str:
    """Return the name of the processor.

    Returns
    -------
    str
        The ``model name`` of ``/proc/cpuinfo``, else ``platform.processor()``.
    """
    try:
        with open("/proc/cpuinfo", encoding="utf-8") as handle:
            for line in handle:
                if line.startswith("model name"):
                    return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.processor()


def _median_time(work: Callable[[], object]) -> Tuple[float, object]:
    """Run a function ``RUNS`` times and return the median time.

    Parameters
    ----------
    work : Callable[[], object]
        The function to time. It has no argument.

    Returns
    -------
    Tuple[float, object]
        The median time in seconds and the result of the last run.
    """
    times = []
    result = None
    for _ in range(RUNS):
        start = time.perf_counter()
        result = work()
        times.append(time.perf_counter() - start)
    return float(np.median(times)), result


def _points(lower: np.ndarray, upper: np.ndarray) -> np.ndarray:
    """Make ``N_POINTS`` random points in a box.

    Parameters
    ----------
    lower : np.ndarray
        The lower corner of the box.
    upper : np.ndarray
        The upper corner of the box.

    Returns
    -------
    np.ndarray
        Array of shape ``(N_POINTS, 3)``.
    """
    rng = np.random.default_rng(SEED)
    return lower + rng.random((N_POINTS, 3)) * (upper - lower)


def main(out_path: str) -> None:
    """Measure the lookup times and write them as JSON.

    Parameters
    ----------
    out_path : str
        The path of the JSON file to write.
    """
    split = TetMesh([0.0, 0.0, 0.0], CELLS, [1.0, 1.0, 1.0])
    nodes = np.asarray(split.nodes)
    elements = np.asarray(split.elements)
    neighbours = np.asarray(split.neighbours)
    build_s, _ = _median_time(lambda: UnStructuredTetMesh(nodes, elements, neighbours))

    fixture_nodes = np.loadtxt(FIXTURE_DIR / "nodes.txt")
    fixture_elements = np.loadtxt(FIXTURE_DIR / "elements.txt").astype(np.int64)
    fixture_neighbours = np.loadtxt(FIXTURE_DIR / "neighbours.txt").astype(np.int64)
    fixture = UnStructuredTetMesh(fixture_nodes, fixture_elements, fixture_neighbours)
    points = _points(fixture_nodes.min(axis=0), fixture_nodes.max(axis=0))
    query_s, _ = _median_time(lambda: fixture.evaluate_shape(points))

    split_points = _points(nodes.min(axis=0), nodes.max(axis=0))
    tetmesh_query_s, _ = _median_time(lambda: split.get_element_for_location(split_points))

    result = {
        "cpu": _cpu(),
        "n_points": N_POINTS,
        "n_elements": int(fixture_elements.shape[0]),
        "runs": RUNS,
        "unstructured": {"build_s": build_s, "query_s": query_s},
        "tetmesh_query_s": tetmesh_query_s,
    }
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(result, handle, indent=2)
        handle.write("\n")


if __name__ == "__main__":
    main(sys.argv[1])
