"""Make the mesh fixtures ``mesh/*.json`` for the native PLI and P2 methods.

Use:
    python -I make_mesh_fixtures.py           write all files in ``mesh/``
    python -I make_mesh_fixtures.py NAME ...  write only these fixtures

The row weight fixtures ``row_weights_box_delaunay_p1`` and ``_p2`` (spec 029) are not in the
default list. Name them to write them.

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

The fold fixtures (``fold_an_fold_p1`` and ``_p2``, SC-003) are the cylindrical
fold ``z = z0 + A sin(k x)``, ``k = 2 pi / L``. The vector fields are, with
``t = atan(A k cos(k x))``:

* fold axis ``a = (0, 1, 0)``;
* fold direction ``d = (cos t, 0, sin t)``, tangent to the folded surface;
* dip isogon ``g = (-sin t, 0, cos t)``, the upward normal of the surface.

``DiscreteFoldInterpolator`` (order 1) and ``P2FoldInterpolator`` (order 2)
solve them with weight 1 for ``d``, ``a`` and the norm (target 1 along ``g``)
and with no fold regularisation. Extra keys: ``fold`` (``rule``: the sample
rules, ``weights``) and ``misfit_python`` (one value for each rule): the RMS of
the cosine of the angle between the field gradient and ``d`` and ``a``, both in
one mean, at ``eval_points``. The order 1 sample point is the element centre
(``centroid``). The ``expected_*`` keys are the solution with the last rule.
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
from LoopStructural.interpolators import (
    DiscreteFoldInterpolator,
    P1Interpolator,
    P2Interpolator,
)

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

# The fold fixtures: split-grid box, amplitude and wave number of the fold.
FOLD_NAMES = ["fold_an_fold_p1", "fold_an_fold_p2"]
FOLD_SIZE = np.array([1000.0, 1000.0, 500.0])
FOLD_CELLS = np.array([10, 10, 5])
FOLD_A = 50.0
FOLD_K = 2.0 * np.pi / 500.0
FOLD_WEIGHTS = {"orientation": 1.0, "axis": 1.0, "normalisation": 1.0, "norm": 1.0}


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


def _observations(case: str, kinds: tuple[str, ...] | None = None) -> list[dict]:
    """Make the noise-free data of a case.

    Parameters
    ----------
    case : str
        Key of ``CASES``.
    kinds : tuple of str, optional
        Data kinds to make, in place of those of the case.

    Returns
    -------
    list of dict
        One item for each data kind, with numpy arrays.
    """
    mesh, origin, size, cells, seed, case_kinds = CASES[case]
    kinds = kinds or case_kinds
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


class _AnalyticFold:
    """The fold geometry that the Python fold interpolators ask for."""

    def get_deformed_orientation(
        self, points: np.ndarray
    ) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return the fold direction, fold axis and dip isogon.

        Parameters
        ----------
        points : np.ndarray
            Points (n, 3).

        Returns
        -------
        tuple of np.ndarray
            ``d``, ``a`` and ``g`` of the module text, each (n, 3).
        """
        t = np.arctan(FOLD_A * FOLD_K * np.cos(FOLD_K * points[:, 0]))
        zero = np.zeros_like(t)
        direction = np.column_stack([np.cos(t), zero, np.sin(t)])
        axis = np.column_stack([zero, zero + 1.0, zero])
        isogon = np.column_stack([-np.sin(t), zero, np.cos(t)])
        return direction, axis, isogon


def _fold_observations() -> list[dict]:
    """Make the data of the ``an_fold`` case of spec 008.

    Returns
    -------
    list of dict
        Values on 3 horizons and normals on the middle horizon.
    """
    xy = np.array([[x, y] for x in range(100, 1000, 100) for y in range(100, 1000, 200)])
    x = xy[:, 0]
    height = FOLD_A * np.sin(FOLD_K * x)
    levels = (150.0, 250.0, 350.0)
    points = np.vstack([np.column_stack([xy, z0 + height]) for z0 in levels])
    values = np.repeat([z0 - 250.0 for z0 in levels], len(xy))
    slope = FOLD_A * FOLD_K * np.cos(FOLD_K * x)
    normals = np.column_stack([-slope, np.zeros(len(xy)), np.ones(len(xy))])
    normals /= np.linalg.norm(normals, axis=1)[:, None]
    return [
        {"kind": "value", "points": points, "values": values, "weights": np.ones(len(points))},
        {
            "kind": "normal",
            "points": np.column_stack([xy, 250.0 + height]),
            "vectors": normals,
            "weights": np.ones(len(xy)),
        },
    ]


def _solve(
    name: str,
    interpolator: P1Interpolator | P2Interpolator,
    observations: list[dict],
    **kwargs: object,
) -> None:
    """Add the data to a Python interpolator and solve it.

    Parameters
    ----------
    name : str
        Fixture name, for the error message.
    interpolator : P1Interpolator or P2Interpolator
        Empty interpolator.
    observations : list of dict
        Data items, one for each kind.
    **kwargs
        More arguments of ``setup_interpolator``.

    Raises
    ------
    RuntimeError
        The cg solve did not converge.
    """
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
        cgw=SETTINGS["regularisation"], steepness_weight=SETTINGS["steepness_weight"], **kwargs
    )
    solver_kwargs = {"rtol": SETTINGS["tol"], "atol": 0.0, "maxiter": SETTINGS["max_iter"]}
    if not interpolator.solve_system("cg", solver_kwargs=solver_kwargs):
        raise RuntimeError(f"{name}: the Python cg solve did not converge")


def _eval_points(origin: np.ndarray, size: np.ndarray) -> np.ndarray:
    """Return ``N_EVAL`` random points in the box (seed 0).

    Parameters
    ----------
    origin : np.ndarray
        Minimum corner of the box.
    size : np.ndarray
        Size of the box on each axis.

    Returns
    -------
    np.ndarray
        Points (N_EVAL, 3).
    """
    # Random points: they are not on a shared face, where the element is not unique.
    rng = np.random.default_rng(0)
    points = np.array(origin) + np.array(size) * rng.uniform(0.001, 0.999, size=(N_EVAL, 3))
    return np.round(points, 6)


def _result(
    name: str,
    interpolator: P1Interpolator | P2Interpolator,
    observations: list[dict],
    points: np.ndarray,
) -> dict:
    """Collect the content of a fixture from a solved interpolator.

    Parameters
    ----------
    name : str
        Fixture name. It ends with the element order.
    interpolator : P1Interpolator or P2Interpolator
        Solved interpolator.
    observations : list of dict
        Data items, one for each kind.
    points : np.ndarray
        Evaluation points (n, 3).

    Returns
    -------
    dict
        The content of the JSON file. Arrays are numpy arrays.
    """
    order = int(name[-1])
    out = {
        "name": name,
        "order": order,
        "nodes": np.asarray(interpolator.support.nodes),
        "elements": np.asarray(interpolator.support.elements),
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


def _build_fold(name: str) -> dict:
    """Solve one fold fixture with Python, for each sample rule.

    Parameters
    ----------
    name : str
        Fixture name, one of ``FOLD_NAMES``.

    Returns
    -------
    dict
        The content of the JSON file. Arrays are numpy arrays.
    """
    # Import here: ``loop_interpolation`` must load after ``LoopStructural`` (import
    # cycle), and the import sort puts it first at module level.
    from loop_interpolation import P2FoldInterpolator

    order = int(name[-1])
    support = (TetMesh if order == 1 else P2UnstructuredTetMesh)(
        origin=np.zeros(3), step_vector=FOLD_SIZE / FOLD_CELLS, nsteps_cells=FOLD_CELLS
    )
    fold = _AnalyticFold()
    observations = _fold_observations()
    points = _eval_points(np.zeros(3), FOLD_SIZE)
    direction, axis, _ = fold.get_deformed_orientation(points)
    weights = {
        "fold_orientation": FOLD_WEIGHTS["orientation"],
        "fold_axis_w": FOLD_WEIGHTS["axis"],
        "fold_normalisation": FOLD_WEIGHTS["normalisation"],
        "fold_norm": FOLD_WEIGHTS["norm"],
        "dgz_alignment": "none",
    }
    rules = ["centroid"] if order == 1 else ["centroid", "gauss4"]
    misfit = {}
    for rule in rules:
        if order == 1:
            interpolator = DiscreteFoldInterpolator(support, fold)
            extra = {"fold_regularisation": None}
        else:
            interpolator = P2FoldInterpolator(support, fold)
            extra = {"sample_rule": rule}
        _solve(name, interpolator, observations, fold_weights={**weights, **extra})
        gradient = interpolator.evaluate_gradient(points)
        gradient /= np.linalg.norm(gradient, axis=1)[:, None]
        cosines = np.concatenate([np.sum(gradient * v, axis=1) for v in (direction, axis)])
        misfit[rule] = float(np.sqrt(np.mean(cosines**2)))
    out = _result(name, interpolator, observations, points)
    out["fold"] = {"rule": rules, "weights": dict(FOLD_WEIGHTS)}
    out["misfit_python"] = misfit
    return out


def build(name: str) -> dict:
    """Solve one fixture with Python.

    Parameters
    ----------
    name : str
        Fixture name, one of ``NAMES``, ``FOLD_NAMES`` or ``ROW_WEIGHT_NAMES``.

    Returns
    -------
    dict
        The content of the JSON file. Arrays are numpy arrays.
    """
    if name in FOLD_NAMES:
        return _build_fold(name)
    if name in ROW_WEIGHT_NAMES:
        return build_row_weights(name)
    case, order = name.rsplit("_p", 1)
    order = int(order)
    _, origin, size, _, _, _ = CASES[case]
    interpolator = (P1Interpolator if order == 1 else P2Interpolator)(_support(case, order))
    observations = _observations(case)
    _solve(name, interpolator, observations)
    return _result(name, interpolator, observations, _eval_points(origin, size))


# Names of the row weight fixtures (spec 029).
ROW_WEIGHT_NAMES = ["row_weights_box_delaunay_p1", "row_weights_box_delaunay_p2"]
# Weight of the orthogonal entry of the row weight fixtures.
ORTHOGONAL_WEIGHT = 2.0


def build_row_weights(name: str) -> dict:
    """Set up one Python interpolator and write the weight of each row. No solve.

    The data are value, gradient, normal and tangent data (tangent data with
    ``add_tangent_constraints``), the regularisation, and one orthogonal entry at the element
    barycentres (weight ``ORTHOGONAL_WEIGHT``, ``element_weighted=True``).

    Parameters
    ----------
    name : str
        Fixture name, one of ``ROW_WEIGHT_NAMES``.

    Returns
    -------
    dict
        ``nodes``, ``elements``, ``faces`` (the 2 elements of each shared face, as
        ``shared_element_relationships``), ``blocks`` (for each block name: ``keys`` and
        ``weights``), ``observations``, ``orthogonal`` (``points``, ``vectors``, ``weight``)
        and ``settings``. A key is the 2 elements of a face row sorted, ``[e, e]`` for an
        element row (orthogonal, steepness), and ``[i, i]`` for a row of point ``i``.
    """
    case = "box_delaunay"
    order = int(name[-1])
    support = _support(case, order)
    interpolator = (P1Interpolator if order == 1 else P2Interpolator)(support)
    observations = _observations(case, tuple(COUNTS))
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
    # The orthogonal entry: one point at each element barycentre.
    points = np.asarray(support.barycentre)
    vectors = np.cross(
        _field_gradient((points - [0, 0, 0]) / (10, 8, 6), np.array([10.0, 8.0, 6.0])),
        np.random.default_rng(7).normal(size=points.shape),
    )
    interpolator.add_gradient_orthogonal_constraints(
        points,
        vectors.copy(),
        w=ORTHOGONAL_WEIGHT,
        name="orthogonal",
        element_weighted=True,
    )

    faces = np.sort(np.asarray(support.shared_element_relationships), axis=1)
    n_points = {item["kind"]: len(item["points"]) for item in observations}
    inner = np.flatnonzero(np.all(np.asarray(support.neighbours) >= 0, axis=1))
    point_keys = {
        "value": np.arange(n_points["value"]),
        "gradient": np.tile(np.arange(n_points["gradient"]), 2),
        "norm": np.repeat(np.arange(n_points["normal"]), 3),
        # the default name of the tangent data block: P1 and P2 differ
        "undefined gradient orthogonal constraint": np.arange(n_points["tangent"]),
        "gradient orthogonal": np.arange(n_points["tangent"]),
        "orthogonal": np.arange(len(points)),
    }
    blocks = {}
    for block_name, block in interpolator.constraints.items():
        if block_name in point_keys:
            index = point_keys[block_name]
            keys = np.column_stack([index, index])
        elif block_name.startswith("gradsteepness_"):
            keys = np.column_stack([inner, inner])
        elif block_name == "edge jump" or block_name.startswith("shared element jump cp"):
            keys = faces
        else:
            raise RuntimeError(f"{name}: no keys for the block {block_name}")
        if len(keys) != len(block["w"]):
            raise RuntimeError(f"{name}: block {block_name} has {len(block['w'])} rows")
        blocks[block_name] = {"keys": keys, "weights": np.asarray(block["w"])}
    # The Rust name of the tangent data block is "tangent".
    blocks["tangent"] = blocks.pop(
        "undefined gradient orthogonal constraint" if order == 1 else "gradient orthogonal"
    )
    return {
        "name": name,
        "order": order,
        "nodes": np.asarray(support.nodes),
        "elements": np.asarray(support.elements),
        "faces": faces,
        "blocks": blocks,
        "observations": observations,
        "orthogonal": {"points": points, "vectors": vectors, "weight": ORTHOGONAL_WEIGHT},
        "settings": dict(SETTINGS),
    }


def main() -> None:
    """Write the fixtures of the command line, or all fixtures."""
    OUT.mkdir(exist_ok=True)
    for name in sys.argv[1:] or NAMES + FOLD_NAMES:
        path = OUT / f"{name}.json"
        # allow_nan=False: a point outside the mesh must stop the script
        text = json.dumps(
            build(name), separators=(",", ":"), default=np.ndarray.tolist, allow_nan=False
        )
        path.write_text(text + "\n")
        print(f"wrote {path} ({path.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
