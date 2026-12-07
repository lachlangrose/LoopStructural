"""Make the mesh fixtures ``mesh/*.json`` for the native PLI and P2 methods.

Use:
    python -I make_mesh_fixtures.py      write all files in ``mesh/``

``tests/native/test_mesh_fixtures.py`` makes each fixture again and compares it
with the file.

Each file is one problem for one element order. The expected values are the
solution of ``P1Interpolator`` (order 1) or ``P2Interpolator`` (order 2) with
``solver="cg"``, rtol 1e-14. With rtol 1e-12 the order 2 solve is only exact to
about 3e-8 of the field range, more than the 1e-8 that the port must meet, so
``settings.tol`` is 1e-14.

Keys (all arrays are nested lists, one inner list for each point or element):
``name``, ``order``, ``nodes``, ``elements`` (Python node order, not all have a
positive volume), ``observations`` (``kind``, ``points``, ``values`` or
``vectors``, ``weights``), ``settings``, ``eval_points``, ``expected_nodes``,
``expected_values``, ``expected_gradients`` and, for order 2, ``expected_d2``.

The columns of ``expected_d2`` are xx, xy, xz, yy, yz, zz, the order that
Python ``evaluate_d2`` returns (its docstring gives a different order, which is
not correct).

The Python rows that make the expected values:

* All rows are divided by their norm (right side too), then get the weight.
  The ridge factor is 1e-8.
* Value: weight = data weight. Gradient: a strike row and a dip row, weight =
  data weight. Normal: one row for each axis, weight = data weight.
* Tangent: weight = data weight, but order 1 also multiplies it by the element
  volume.
* Regularisation: edge jumps with weight 0.1 (order 2: weight 0.1 / 6 at each of
  3 face points). Order 2 also has 6 second-derivative rows with weight 0.01 for
  each element that has 4 neighbours.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from scipy.spatial import Delaunay

HERE = Path(__file__).resolve().parent
OUT = HERE / "mesh"

# Put the packages of this repository first on the import path. This also works
# with ``python -I``, which ignores PYTHONPATH.
_ROOT = HERE.parents[2]
for _src in (
    _ROOT,
    _ROOT / "packages" / "loop_common" / "src",
    _ROOT / "packages" / "loop_interpolation" / "src",
):
    if _src.is_dir() and str(_src) not in sys.path:
        sys.path.insert(0, str(_src))

from LoopStructural.common.supports._3d_p2_tetra import P2UnstructuredTetMesh
from LoopStructural.common.supports._3d_structured_tetra import TetMesh
from LoopStructural.common.supports._3d_unstructured_tetra import (
    UnStructuredTetMesh,
)
from LoopStructural.interpolators import P1Interpolator, P2Interpolator

SETTINGS = {
    "regularisation": 0.1,
    "steepness_weight": 0.01,
    "sample_rule": "gauss4",
    "tol": 1e-14,
    "max_iter": 100000,
}
N_EVAL = 10_000
# Number of points of each observation kind.
COUNTS = {"value": 150, "gradient": 40, "normal": 40, "tangent": 40}

# name: mesh type, origin, size, number of cells (split grid only), seed, data kinds
CASES = {
    "cube_split": ("split", (0, 0, 0), (6, 6, 6), (6, 6, 6), 1, tuple(COUNTS)),
    "box_delaunay": ("delaunay", (0, 0, 0), (10, 8, 6), None, 2, ("value", "gradient")),
    "box_split_long": ("split", (-2, 1, 3), (15, 7.2, 3.2), (10, 6, 4), 3, tuple(COUNTS)),
}
NAMES = [f"{case}_p{order}" for case in CASES for order in (1, 2)]


def _field(u: np.ndarray) -> np.ndarray:
    """Return the scalar field (planar trend plus curved part).

    Parameters
    ----------
    u : np.ndarray
        Points (n, 3) in box coordinates, 0 to 1 on each axis.

    Returns
    -------
    np.ndarray
        Field values (n,).
    """
    x, y, z = u.T
    return 2.0 * x + y + 3.0 * z + 0.5 * np.sin(3.0 * x) + 0.8 * y * y - 0.6 * x * z


def _field_gradient(u: np.ndarray, size: np.ndarray) -> np.ndarray:
    """Return the gradient of ``_field`` in model coordinates.

    Parameters
    ----------
    u : np.ndarray
        Points (n, 3) in box coordinates.
    size : np.ndarray
        Size of the box on each axis.

    Returns
    -------
    np.ndarray
        Gradients (n, 3).
    """
    x, y, z = u.T
    g = np.column_stack([2.0 + 1.5 * np.cos(3.0 * x) - 0.6 * z, 1.0 + 1.6 * y, 3.0 - 0.6 * x])
    return g / size


def _support(case: str, order: int) -> TetMesh | UnStructuredTetMesh:
    """Build the Python support of a case.

    Parameters
    ----------
    case : str
        Key of ``CASES``.
    order : int
        Element order, 1 or 2.

    Returns
    -------
    TetMesh or UnStructuredTetMesh
        The tetrahedral mesh.
    """
    kind, origin, size, cells, seed, _ = CASES[case]
    origin = np.array(origin, dtype=float)
    size = np.array(size, dtype=float)
    if kind == "split":
        cells = np.array(cells)
        if order == 1:
            return TetMesh(origin=origin, nsteps_cells=cells, step_vector=size / cells)
        return P2UnstructuredTetMesh(origin=origin, step_vector=size / cells, nsteps_cells=cells)
    # 800 nodes: the 8 box corners and random nodes, so the mesh fills the box.
    rng = np.random.default_rng(seed)
    corners = np.array([[i, j, k] for i in (0, 1) for j in (0, 1) for k in (0, 1)])
    nodes = origin + size * np.vstack([corners, rng.uniform(size=(792, 3))])
    nodes = np.round(nodes, 6)
    tri = Delaunay(nodes)
    # The setup diagnostics call inside(), which needs the box of the mesh.
    box = {"origin": origin, "step_vector": size, "nsteps_cells": np.ones(3)}
    if order == 1:
        mesh = UnStructuredTetMesh(nodes, tri.simplices, tri.neighbors)
        for key, value in box.items():
            setattr(mesh, key, value)
        return mesh
    corner_pairs = np.array([[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]])
    edges = np.sort(tri.simplices[:, corner_pairs], axis=2).reshape(-1, 2)
    unique, inverse = np.unique(edges, axis=0, return_inverse=True)
    elements = np.zeros((len(tri.simplices), 10), dtype=np.int64)
    elements[:, :4] = tri.simplices
    elements[:, [6, 9, 5, 7, 8, 4]] = len(nodes) + inverse.reshape(-1, 6)
    midpoints = 0.5 * (nodes[unique[:, 0]] + nodes[unique[:, 1]])
    return P2UnstructuredTetMesh(np.vstack([nodes, midpoints]), elements, tri.neighbors, **box)


def _observations(case: str) -> list[dict]:
    """Make the noise-free data of a case.

    Parameters
    ----------
    case : str
        Key of ``CASES``.

    Returns
    -------
    list of dict
        One item for each data kind, with numpy arrays.
    """
    mesh, origin, size, cells, seed, kinds = CASES[case]
    origin = np.array(origin, dtype=float)
    size = np.array(size, dtype=float)
    rng = np.random.default_rng(100 + seed)
    out = []
    for kind in kinds:
        n = COUNTS[kind]
        points = origin + size * rng.uniform(0.02, 0.98, size=(n, 3))
        if mesh == "split" and kind == "value":
            # Each of the 8 box corners of a split grid has an element with one
            # neighbour. With no data in it, the order 2 field is not unique
            # there (no steepness row, one free quadratic mode).
            corners = np.array([[i, j, k] for i in (0, 1) for j in (0, 1) for k in (0, 1)])
            points[:8] = origin + corners * size + (1 - 2 * corners) * size / cells / 5
        points = np.round(points, 6)
        u = (points - origin) / size
        item = {"kind": kind, "points": points}
        if kind == "value":
            item["values"] = _field(u)
        else:
            vectors = _field_gradient(u, size)
            if kind != "normal":
                if kind == "tangent":
                    vectors = np.cross(vectors, rng.normal(size=(n, 3)))
                vectors /= np.linalg.norm(vectors, axis=1)[:, None]
            item["vectors"] = vectors
        item["weights"] = np.round(rng.uniform(0.5, 2.0, n), 3)
        out.append(item)
    return out


def build(name: str) -> dict:
    """Solve one fixture with Python.

    Parameters
    ----------
    name : str
        Fixture name, one of ``NAMES``.

    Returns
    -------
    dict
        The content of the JSON file. Arrays are numpy arrays.

    Raises
    ------
    RuntimeError
        The cg solve did not converge.
    """
    case, order = name.rsplit("_p", 1)
    order = int(order)
    _, origin, size, _, _, _ = CASES[case]
    support = _support(case, order)
    interpolator = (P1Interpolator if order == 1 else P2Interpolator)(support)
    observations = _observations(case)
    setters = {
        "value": interpolator.set_value_constraints,
        "gradient": interpolator.set_gradient_constraints,
        "normal": interpolator.set_normal_constraints,
        "tangent": interpolator.set_tangent_constraints,
    }
    for item in observations:
        data = item["values" if item["kind"] == "value" else "vectors"]
        setters[item["kind"]](np.column_stack([item["points"], data, item["weights"]]))
    interpolator.setup_interpolator(
        cgw=SETTINGS["regularisation"], steepness_weight=SETTINGS["steepness_weight"]
    )
    solver_kwargs = {"rtol": SETTINGS["tol"], "atol": 0.0, "maxiter": SETTINGS["max_iter"]}
    if not interpolator.solve_system("cg", solver_kwargs=solver_kwargs):
        raise RuntimeError(f"{name}: the Python cg solve did not converge")
    # Random points: they are not on a shared face, where the element is not unique.
    rng = np.random.default_rng(0)
    points = np.array(origin) + np.array(size) * rng.uniform(0.001, 0.999, size=(N_EVAL, 3))
    points = np.round(points, 6)
    out = {
        "name": name,
        "order": order,
        "nodes": np.asarray(support.nodes),
        "elements": np.asarray(support.elements),
        "observations": observations,
        "settings": dict(SETTINGS),
        "eval_points": points,
        "expected_nodes": np.asarray(interpolator.c),
        "expected_values": interpolator.evaluate_value(points),
        "expected_gradients": interpolator.evaluate_gradient(points),
    }
    if order == 2:
        out["expected_d2"] = interpolator.evaluate_d2(points)
    return out


def main() -> None:
    """Write all fixture files."""
    OUT.mkdir(exist_ok=True)
    for name in NAMES:
        path = OUT / f"{name}.json"
        # allow_nan=False: a point outside the mesh must stop the script
        text = json.dumps(
            build(name), separators=(",", ":"), default=np.ndarray.tolist, allow_nan=False
        )
        path.write_text(text + "\n")
        print(f"wrote {path} ({path.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
