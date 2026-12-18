"""Make the mesh fixtures ``mesh/*.json`` for the native PLI and P2 methods.

Use:
    python -I make_mesh_fixtures.py           write all files in ``mesh/``
    python -I make_mesh_fixtures.py NAME ...  write only these fixtures

The row weight fixtures ``row_weights_box_delaunay_p1`` and ``_p2`` (spec 029) are not in the
default list. Name them to write them. The fold row weight fixtures ``row_weights_fold_split_p1``
and ``_p2`` (spec 025) are in the default list.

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


def _fold_support(order: int) -> TetMesh | P2UnstructuredTetMesh:
    """Build the split grid of the fold fixtures.

    Parameters
    ----------
    order : int
        Element order, 1 or 2.

    Returns
    -------
    TetMesh or P2UnstructuredTetMesh
        The tetrahedral mesh of ``FOLD_CELLS`` cells in the box ``FOLD_SIZE``.
    """
    return (TetMesh if order == 1 else P2UnstructuredTetMesh)(
        origin=np.zeros(3), step_vector=FOLD_SIZE / FOLD_CELLS, nsteps_cells=FOLD_CELLS
    )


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
    support = _fold_support(order)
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
    if name in FOLD_ROW_WEIGHT_NAMES:
        return build_fold_row_weights(name)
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


# Names of the fold row weight fixtures (spec 025).
FOLD_ROW_WEIGHT_NAMES = ["row_weights_fold_split_p1", "row_weights_fold_split_p2"]
# Fold weights of the fold row weight fixtures. All different, so a mix up shows.
FOLD_ROW_WEIGHTS = {
    "fold_orientation": 2.5,
    "fold_axis_w": 1.5,
    "fold_normalisation": 0.5,
    "fold_norm": -1.0,
    "dgz_alignment": "none",
}
FOLD_REGULARISATION = (0.1, 0.02, 0.03)
# Names of the fold constraint blocks, in the order of the fixture.
FOLD_BLOCKS = [
    "fold orientation",
    "fold axis",
    "fold normalisation",
    "fold regularisation 1",
    "fold regularisation 2",
    "fold regularisation 3",
]


def _row_elements(support: TetMesh | P2UnstructuredTetMesh, idc: np.ndarray) -> np.ndarray:
    """Find the element of each row of an element block.

    Parameters
    ----------
    support : TetMesh or P2UnstructuredTetMesh
        The mesh.
    idc : np.ndarray
        Node indices of each row (n, nodes per element).

    Returns
    -------
    np.ndarray
        The element of each row, (n,).

    Raises
    ------
    RuntimeError
        A row has the nodes of no element.
    """
    lookup = {tuple(sorted(row)): i for i, row in enumerate(np.asarray(support.elements).tolist())}
    try:
        return np.array([lookup[tuple(sorted(row))] for row in np.asarray(idc).tolist()])
    except KeyError as error:
        raise RuntimeError("a row of a fold block is not the nodes of one element") from error


def _fold_blocks(
    interpolator: DiscreteFoldInterpolator,
    support: TetMesh | P2UnstructuredTetMesh,
    faces: np.ndarray,
    names: list[str],
    label: str,
) -> dict:
    """Collect the ``keys`` and ``weights`` of the named blocks of an interpolator.

    Parameters
    ----------
    interpolator : DiscreteFoldInterpolator
        Interpolator after ``setup_interpolator``.
    support : TetMesh or P2UnstructuredTetMesh
        The mesh.
    faces : np.ndarray
        The 2 elements of each shared face, sorted. The keys of the regularisation rows.
    names : list of str
        Block names to collect.
    label : str
        Fixture name, for the error message.

    Returns
    -------
    dict
        For each block name: ``keys`` (one key for each row, as ``build_row_weights``) and
        ``weights`` (the ``w`` of the block).

    Raises
    ------
    RuntimeError
        A block is missing or has a number of rows that does not match its keys.
    """
    blocks = {}
    for block_name in names:
        if block_name not in interpolator.constraints:
            raise RuntimeError(f"{label}: no block {block_name}")
        block = interpolator.constraints[block_name]
        weights = np.asarray(block["w"])
        if block_name.startswith("fold regularisation"):
            keys = faces
        else:
            # the stored entries of a row are the nodes of its element
            idc = block["matrix"].tocsr().indices.reshape(len(weights), -1)
            element = _row_elements(support, idc)
            keys = np.column_stack([element, element])
        if len(keys) != len(weights):
            raise RuntimeError(f"{label}: block {block_name} has {len(weights)} rows")
        blocks[block_name] = {"keys": keys, "weights": weights}
    return blocks


def _fold_frame_block(support: TetMesh, label: str) -> dict:
    """Make the orthogonal block of coordinate 1 of a structural frame on the fold support.

    The frame has one value row on coordinate 0 and one on coordinate 1. The orthogonal
    rows sample each element (``step=1``) at its barycentre with weight 1.

    Parameters
    ----------
    support : TetMesh
        The P1 fold mesh. All 3 coordinates use it.
    label : str
        Fixture name, for the error message.

    Returns
    -------
    dict
        ``keys`` and ``weights`` of the block ``frame orthogonal``.

    Raises
    ------
    RuntimeError
        The block has a number of rows that is not the number of elements.
    """
    import pandas as pd

    from LoopStructural.geometry import BoundingBox
    from LoopStructural.modelling.features.builders import StructuralFrameBuilder

    box = BoundingBox(origin=np.zeros(3), maximum=FOLD_SIZE)
    builder = StructuralFrameBuilder("PLI", box, nelements=500, name="frame")
    # The builders make their own mesh. Use the mesh of the fold fixture.
    for part in builder.builders:
        part._interpolator = P1Interpolator(support)
        part.feature.interpolator = part._interpolator
        # else the build makes a new mesh of the old number of elements
        part.update_build_arguments({"nelements": support.n_elements})
    # one gradient row and 2 value rows (one value row for coordinate 0 alone is not enough
    # for the builder), the other columns are NaN
    columns = ["X", "Y", "Z", "val", "gx", "gy", "gz", "nx", "ny", "nz", "tx", "ty", "tz", "w"]
    columns += ["interface", "l", "u", "pair_id"]
    rows = pd.DataFrame(np.nan, index=range(3), columns=columns)
    rows.loc[:, ["X", "Y", "Z"]] = [
        [250.0, 500.0, 250.0],
        [750.0, 500.0, 250.0],
        [500.0, 500.0, 250.0],
    ]
    rows.loc[:, "w"] = 1.0
    rows.loc[0:1, "val"] = [0.0, 1.0]
    rows.loc[2, ["gx", "gy", "gz"]] = [1.0, 0.0, 0.0]
    rows["feature_name"] = "frame"
    for coord in (0, 1):
        builder.builders[coord].add_data_from_data_frame(rows.assign(coord=coord))
    builder.build(w1=1.0, w2=0.0, w3=0.0, step=1, regularisation=[1.0, 1.0, 1.0])
    # Make the coordinate 1 system. Its orthogonal rows are the block of the reference.
    builder.builders[0].feature.evaluate_value(np.asarray(support.barycentre)[:1])
    builder.builders[1].feature.evaluate_value(np.asarray(support.barycentre)[:1])
    block = builder.builders[1].interpolator.constraints["frame__0_orthogonal"]
    weights = np.asarray(block["w"])
    if len(weights) != support.n_elements:
        raise RuntimeError(f"{label}: the frame block has {len(weights)} rows")
    element = np.arange(len(weights))
    return {"keys": np.column_stack([element, element]), "weights": weights}


def build_fold_row_weights(name: str) -> dict:
    """Set up the fold interpolators and write the weight of each fold row. No solve.

    The data are the value and normal data of ``_fold_observations``. The fold is
    ``_AnalyticFold`` and the weights are ``FOLD_ROW_WEIGHTS``. Order 1 is a
    ``DiscreteFoldInterpolator`` with ``FOLD_REGULARISATION``, and a structural frame on the
    same mesh. Order 2 is a ``P2FoldInterpolator`` with no regularisation, for the sample rules
    ``centroid`` and ``gauss4``.

    Parameters
    ----------
    name : str
        Fixture name, one of ``FOLD_ROW_WEIGHT_NAMES``.

    Returns
    -------
    dict
        ``nodes``, ``elements``, ``faces`` (as ``build_row_weights``), ``observations``,
        ``fold`` (``weights`` and, for order 1, ``regularisation``) and ``settings``. Order 1
        has ``blocks`` (the fold blocks and ``frame orthogonal``). Order 2 has ``rules``: for
        each sample rule, ``blocks``. A block has ``keys`` and ``weights`` (see
        ``_fold_blocks``). A fold row key is ``[e, e]`` for the element ``e`` of the row.
    """
    # Import here: see ``_build_fold``.
    from loop_interpolation import P2FoldInterpolator

    order = int(name[-1])
    support = _fold_support(order)
    observations = _fold_observations()
    faces = np.sort(np.asarray(support.shared_element_relationships), axis=1)
    out = {
        "name": name,
        "order": order,
        "nodes": np.asarray(support.nodes),
        "elements": np.asarray(support.elements),
        "faces": faces,
        "observations": observations,
        "fold": {
            "weights": {k: v for k, v in FOLD_ROW_WEIGHTS.items() if k != "dgz_alignment"},
        },
        "settings": dict(SETTINGS),
    }
    rules = [None] if order == 1 else ["centroid", "gauss4"]
    by_rule = {}
    for rule in rules:
        if order == 1:
            interpolator = DiscreteFoldInterpolator(support, _AnalyticFold())
            extra = {"fold_regularisation": FOLD_REGULARISATION}
            names = FOLD_BLOCKS
        else:
            interpolator = P2FoldInterpolator(support, _AnalyticFold())
            extra = {"sample_rule": rule}
            names = FOLD_BLOCKS[:3]
        setters = {
            "value": interpolator.set_value_constraints,
            "normal": interpolator.set_normal_constraints,
        }
        for item in observations:
            data = item["values" if item["kind"] == "value" else "vectors"]
            setters[item["kind"]](np.column_stack([item["points"], data, item["weights"]]))
        interpolator.setup_interpolator(
            cgw=SETTINGS["regularisation"],
            steepness_weight=SETTINGS["steepness_weight"],
            fold_weights={**FOLD_ROW_WEIGHTS, **extra},
        )
        by_rule[rule] = _fold_blocks(interpolator, support, faces, names, name)
    if order == 1:
        out["fold"]["regularisation"] = list(FOLD_REGULARISATION)
        out["blocks"] = by_rule[None]
        out["blocks"]["frame orthogonal"] = _fold_frame_block(support, name)
    else:
        out["rules"] = {rule: {"blocks": blocks} for rule, blocks in by_rule.items()}
    return out


def main() -> None:
    """Write the fixtures of the command line, or all fixtures."""
    OUT.mkdir(exist_ok=True)
    for name in sys.argv[1:] or NAMES + FOLD_NAMES + FOLD_ROW_WEIGHT_NAMES:
        path = OUT / f"{name}.json"
        # allow_nan=False: a point outside the mesh must stop the script
        text = json.dumps(
            build(name), separators=(",", ":"), default=np.ndarray.tolist, allow_nan=False
        )
        path.write_text(text + "\n")
        print(f"wrote {path} ({path.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
