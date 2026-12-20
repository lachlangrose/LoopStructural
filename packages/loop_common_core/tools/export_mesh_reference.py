"""Write the reference data for the native structured tetrahedral mesh.

The Python ``TetMesh`` and ``P2TetMesh`` classes are the reference. This tool
writes their mesh tables and their shape function values to files. The Rust
tests read these files and compare them with the native mesh.

Usage::

    python export_mesh_reference.py <output directory>
"""

import json
import sys
from pathlib import Path
from typing import Any, Dict, List

import numpy as np
from loop_common.supports import P2TetMesh, TetMesh

# Name, origin, nodes per axis, step vector.
GRIDS = [
    ("unit", [0.0, 0.0, 0.0], [5, 5, 5], [1.0, 1.0, 1.0]),
    ("aniso", [10.0, -3.0, 2.0], [7, 5, 4], [0.5, 2.0, 1.5]),
    ("small", [0.0, 0.0, 0.0], [3, 3, 3], [1.0, 1.0, 1.0]),
    ("rect", [-3.0, 2.0, 1.0], [7, 5, 4], [2.0, 0.7, 1.3]),
    ("thin", [0.0, 0.0, 0.0], [9, 9, 3], [1.0, 1.0, 0.001]),
]
SAMPLE_GRID = "aniso"
SAMPLE_COUNT = 10_000
SAMPLE_SEED = 14
MIN_BARYCENTRIC = 1e-6


def _meshes(origin: List[float], nodes: List[int], step: List[float]):
    """Make the P1 and P2 meshes of one grid.

    Both constructors add one to the value they get, so the cell counts
    (nodes minus one) are the input of both.
    """
    cells = [n - 1 for n in nodes]
    return TetMesh(origin, cells, step), P2TetMesh(origin, cells, step)


def _grid_record(name: str, origin, nodes, step) -> Dict[str, Any]:
    """Make the JSON record of one grid."""
    p1, p2 = _meshes(origin, nodes, step)
    neighbours = np.where(np.asarray(p1.neighbours) < 0, -1, p1.neighbours)
    return {
        "name": name,
        "origin": origin,
        "nsteps": nodes,
        "step_vector": step,
        "p1": {
            "nodes": np.asarray(p1.nodes, dtype=float).tolist(),
            "elements": np.asarray(p1.elements, dtype=int).tolist(),
            "neighbours": neighbours.astype(int).tolist(),
            "pairs": np.asarray(p1.shared_element_relationships, dtype=int).tolist(),
            "face_nodes": np.asarray(p1.shared_elements, dtype=int).tolist(),
            "face_normals": np.asarray(p1.shared_element_norm, dtype=float).tolist(),
        },
        "p2": {
            "nodes": np.asarray(p2.nodes, dtype=float).tolist(),
            "elements": np.asarray(p2.elements, dtype=int).tolist(),
        },
    }


def _write_shape_files(out: Path) -> None:
    """Write the binary shape function files for the sample grid."""
    _, origin, nodes, step = next(g for g in GRIDS if g[0] == SAMPLE_GRID)
    p1, p2 = _meshes(origin, nodes, step)
    low = np.asarray(origin)
    high = low + (np.asarray(nodes) - 1) * np.asarray(step)
    rng = np.random.default_rng(SAMPLE_SEED)
    points = rng.uniform(low, high, size=(SAMPLE_COUNT, 3))

    bary, elements, inside = p1.evaluate_shape(points)
    keep = np.asarray(inside, dtype=bool) & (np.nanmin(bary, axis=1) >= MIN_BARYCENTRIC)
    points, bary, elements = points[keep], bary[keep], np.asarray(elements)[keep]

    n1, _, _ = p1.evaluate_shape(points)
    d1, _, _ = p1.evaluate_shape_derivatives(points)
    n2, _, _ = p2.evaluate_shape(points)
    d2, _, _ = p2.evaluate_shape_derivatives(points)
    count = points.shape[0]

    def rows(shape_n, shape_d, width: int) -> np.ndarray:
        """Join the records of all kept points in one array."""
        n_pad = np.zeros((count, 10))
        n_pad[:, :width] = shape_n
        d_pad = np.zeros((count, 10, 3))
        d_pad[:, :width, :] = np.transpose(shape_d, (0, 2, 1))
        return np.hstack(
            [points, bary, elements[:, None].astype(float), n_pad, d_pad.reshape(count, 30)]
        )

    for file_name, data in (
        ("shape_p1.bin", rows(n1, d1, 4)),
        ("shape_p2.bin", rows(n2, d2, 10)),
    ):
        with open(out / file_name, "wb") as handle:
            handle.write(np.array([count], dtype="<f8").tobytes())
            handle.write(np.ascontiguousarray(data, dtype="<f8").tobytes())


def main(out_dir: str) -> None:
    """Write the three reference files.

    Parameters
    ----------
    out_dir : str
        Directory for ``split_reference.json``, ``shape_p1.bin`` and
        ``shape_p2.bin``. The tool makes the directory if it is missing.
    """
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    grids = [_grid_record(name, origin, nodes, step) for name, origin, nodes, step in GRIDS]
    with open(out / "split_reference.json", "w") as handle:
        json.dump({"grids": grids}, handle)
    _write_shape_files(out)


if __name__ == "__main__":
    main(sys.argv[1])
