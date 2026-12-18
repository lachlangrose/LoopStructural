"""Study the normal-equations systems of the fault frame solves (spec 030, plan D1).

The script builds a mesh fault case with the Python path, reads the constraint blocks of
each coordinate of the fault frame and rebuilds the normal system ``N x = rhs`` that the
Python solve uses::

    N = sum_k A_k^T W_k^2 A_k + ridge^2 I        rhs = sum_k A_k^T W_k^2 b_k

The ``measure`` subcommand runs Jacobi preconditioned CG on each system. It writes the row
norms of the block families, the spread of the diagonal, the iteration count and the
extreme eigenvalues of the preconditioned system. It then compares the Jacobi iterations
with the Python counts of spec 029. A difference of more than 5 percent means that the
captured system is not the solved system. The script then exits with the code 1.

Run it from the repository root::

    python tests/native/study_p2_frame_solve.py measure --case an_fault_throw \\
        --method PLI --out /tmp/s030

The output file is ``measure__{case}__{method}.json``.

The ``variants`` subcommand runs one change at a time on each coordinate: other
preconditioners or other row weights. It writes ``variants__{case}.json`` after each
variant. Do not use AMG or multigrid for the variants, they work poorly with fold
constraints::

    python tests/native/study_p2_frame_solve.py variants --case an_fault_throw \
        --only jacobi ssor_1.0 --out /tmp/s030
"""

from __future__ import annotations

import argparse
import contextlib
import json
import multiprocessing
import pathlib
import re
import resource
import sys
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field, replace
from time import perf_counter

import numpy as np
from scipy import sparse
from scipy.linalg import eigvalsh_tridiagonal
from scipy.sparse.linalg import splu

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import make_mesh_fault_fixtures as fixtures

#: The cases of the study.
CASES = (
    "an_fault_throw",
    "an_fault_tip",
    "ex_fault_1_fault_only",
    "ex_basic_7_fault_parameters_a",
)
#: The relative residual tolerance of the CG stop rule.
RTOL = 1e-8
#: The Python Jacobi counts of spec 029 (verification.md): the 1st, 2nd and 3rd solve.
REFERENCE_ITERATIONS = {
    ("an_fault_throw", "PLI"): (7052, 2877, 1342),
    ("an_fault_throw", "P2"): (78943, 32313, 6405),
}
#: The coordinates in the order of the Python solves: ``c2`` is solved before ``c1``,
#: because ``c1`` has a constraint orthogonal to ``c2``.
#: The spec 029 table lists the counts in solve order.
SOLVE_ORDER = (0, 2, 1)
#: The largest relative difference from a reference count that the self-check accepts.
CHECK_TOLERANCE = 0.05
#: The variants of the ``variants`` subcommand, in the order of the output.
VARIANTS = (
    "jacobi",
    "ssor_1.0",
    "ssor_1.5",
    "ic0",
    "equilibrate",
    "reg_x0.1",
    "reg_x10",
    "steep_x0.1",
    "steep_x10",
    "steep_x100",
    "steep_x1000",
    "steep_adaptive",
    "steep_boundary",
    "steep_boundary_x10",
    "steep_adaptive_boundary",
    "no_measure",
)
#: The names of the system variants. A number can change the factor of a name.
SYSTEM_VARIANT = re.compile(
    r"equilibrate|no_measure|reg_x[0-9.]+|steep_x[0-9.]+"
    r"|steep_adaptive(_boundary)?(_g[0-9.]+)?(_d[0-9.]+)?|steep_boundary(_x[0-9.]+)?"
)
#: The preconditioners that a variant name can use.
PRECONDITIONERS = ("jacobi", "ssor_1.0", "ssor_1.5", "ic0")
#: The families of the blocks, in the order of the output.
FAMILIES = ("regularisation", "value", "gradient", "orthogonal", "norm", "other")


@dataclass
class Block:
    """A constraint block ``w * (matrix x - b)``.

    Attributes
    ----------
    matrix : scipy.sparse.csr_matrix
        The rows of the block, before the weights.
    b : numpy.ndarray
        The right side, one value for each row.
    w : numpy.ndarray
        The weight of each row.
    """

    matrix: sparse.csr_matrix
    b: np.ndarray
    w: np.ndarray


@dataclass
class FrameSystem:
    """The blocks of one solve of a fault frame.

    Attributes
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.
    coordinate : int
        Coordinate of the fault frame, 0, 1 or 2.
    blocks : dict of str to Block
        The constraint blocks, by name.
    ridge : float
        The ridge factor of the solve.
    dof : int
        The number of unknowns.
    fault : str
        Name of the fault.
    atol : float
        The absolute tolerance of the Python CG stop rule.
    extra_blocks : dict of str to Block
        Rows that the Python solve does not have: the steepness rows of the boundary
        elements. Only the variants ``steep_boundary*`` and ``steep_adaptive_boundary``
        use them.
    """

    case: str
    method: str
    coordinate: int
    blocks: dict[str, Block]
    ridge: float
    dof: int
    fault: str = ""
    atol: float = 0.0
    extra_blocks: dict = field(default_factory=dict)


@dataclass
class PcgResult:
    """The result of ``pcg``.

    Attributes
    ----------
    x : numpy.ndarray
        The last iterate.
    iterations : int
        The number of CG steps.
    converged : bool
        True if the stop rule was met.
    seconds : float
        The time of the CG loop.
    lambda_min, lambda_max : float
        The extreme eigenvalues of the Lanczos matrix of the CG steps. They estimate
        the spectrum of ``M^-1 N``.
    kappa : float
        ``lambda_max / lambda_min``.
    residual : float
        The norm of the scaled residual ``|S r|`` at the end.
    stop_limit : float
        The limit of the stop rule, ``max(rtol * |S rhs|, atol)``.
    """

    x: np.ndarray
    iterations: int
    converged: bool
    seconds: float
    lambda_min: float
    lambda_max: float
    kappa: float
    residual: float = float("nan")
    stop_limit: float = float("nan")
    history: dict = field(default_factory=dict, repr=False)


@contextlib.contextmanager
def _record_tolerances() -> Iterator[list]:
    """Record the CG tolerances that the Python solves set.

    Yields
    ------
    list of dict
        The ``atol`` and ``rtol`` of each solve, in order.
    """
    from loop_interpolation import _solver_strategy

    records: list = []
    original = _solver_strategy._set_cg_tolerances

    def record(solver_kwargs: dict, tol: float | None) -> None:
        original(solver_kwargs, tol)
        records.append(
            {"atol": float(solver_kwargs.get("atol", 0.0)), "rtol": solver_kwargs.get("rtol")}
        )

    _solver_strategy._set_cg_tolerances = record
    try:
        yield records
    finally:
        _solver_strategy._set_cg_tolerances = original


def _boundary_blocks(interpolator: object) -> dict[str, Block]:
    """Make the steepness rows of the boundary elements.

    The interpolator makes the steepness rows of the inner elements only. This function
    calls its method ``minimise_grad_steepness`` for all elements, with the same weight
    and weight function, on an empty constraint store. It keeps the rows of the elements
    that have a neighbour of -1 (the boundary elements) and puts the old store back. The
    rows have the same row scaling and the same weight rule as the inner rows.

    Parameters
    ----------
    interpolator : object
        A P2 interpolator that has made its constraints.

    Returns
    -------
    dict of str to Block
        The blocks ``gradsteepness_boundary_{i}``. Empty if the interpolator has no
        steepness rows (PLI).
    """
    if not hasattr(interpolator, "minimise_grad_steepness"):
        return {}
    weights = interpolator.interpolation_weights
    saved = interpolator.constraints
    interpolator.constraints = {}
    try:
        interpolator.minimise_grad_steepness(
            w=weights.get("steepness_weight", 0.01),
            wtfunc=weights.get("steepness_wtfunc", None),
            maskall=True,
        )
        rows = interpolator.constraints
    finally:
        interpolator.constraints = saved
    boundary = np.flatnonzero(~np.all(interpolator.support.neighbours >= 0, axis=1))
    blocks = {}
    for name, c in rows.items():
        if len(c["w"]) != interpolator.support.neighbours.shape[0]:
            raise ValueError(f"{name}: the rows do not map one to one to the elements")
        blocks[name.replace("gradsteepness_", "gradsteepness_boundary_")] = Block(
            matrix=sparse.csr_matrix(c["matrix"])[boundary],
            b=np.asarray(c["b"], dtype=float)[boundary],
            w=np.asarray(c["w"], dtype=float)[boundary],
        )
    return blocks


def frame_systems(case: str, method: str, boundary: bool = False) -> list[FrameSystem]:
    """Build a case and read the systems of the coordinates of its fault frames.

    Parameters
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.
    boundary : bool
        If True, also make the steepness rows of the boundary elements
        (``FrameSystem.extra_blocks``).

    Returns
    -------
    list of FrameSystem
        Three systems for each fault, in the order of the Python solves.
    """
    with _record_tolerances() as tolerances:
        model, _contents, _solves = fixtures._build(case, method)
    systems = []
    for i, fault in enumerate(fixtures.fixtures.FAULT_CASES[case]):
        for coordinate in range(3):
            interpolator = model[fault].builder.builders[coordinate].interpolator
            blocks = {
                name: Block(
                    matrix=sparse.csr_matrix(c["matrix"]),
                    b=np.asarray(c["b"], dtype=float),
                    w=np.asarray(c["w"], dtype=float),
                )
                for name, c in interpolator.constraints.items()
                if len(c["w"]) > 0
            }
            systems.append(
                FrameSystem(
                    case=case,
                    method=method,
                    coordinate=coordinate,
                    blocks=blocks,
                    ridge=float(interpolator.ridge_factor),
                    dof=int(interpolator.dof),
                    fault=fault,
                    atol=tolerances[3 * i + SOLVE_ORDER.index(coordinate)]["atol"],
                    extra_blocks=_boundary_blocks(interpolator) if boundary else {},
                )
            )
    return systems


def normal(
    system: FrameSystem, weights: dict[str, np.ndarray] | None = None
) -> tuple[sparse.csr_matrix, np.ndarray]:
    """Make the normal matrix and the right side of a system.

    Parameters
    ----------
    system : FrameSystem
        The system.
    weights : dict of str to numpy.ndarray, optional
        New row weights for named blocks. They replace ``Block.w``.

    Returns
    -------
    tuple
        ``N = sum A_k^T W_k^2 A_k + ridge^2 I`` and ``rhs = sum A_k^T W_k^2 b_k``.
    """
    weights = weights or {}
    n = sparse.identity(system.dof, format="csr") * system.ridge**2
    rhs = np.zeros(system.dof)
    for name, block in system.blocks.items():
        w = np.asarray(weights.get(name, block.w), dtype=float)
        a = sparse.diags(w) @ block.matrix
        n = n + a.T @ a
        rhs += np.asarray(a.T @ (w * block.b)).reshape(-1)
    return sparse.csr_matrix(n), rhs


def family(name: str) -> str:
    """Map the name of a block to its family.

    Parameters
    ----------
    name : str
        Name of the block.

    Returns
    -------
    str
        One of ``FAMILIES``.
    """
    if name.startswith(("shared element jump", "gradsteepness_", "edge jump")):
        return "regularisation"
    if name.startswith("value"):
        return "value"
    if name.startswith("gradient"):
        return "gradient"
    if "orthogonal" in name:
        return "orthogonal"
    if name.startswith("norm"):
        return "norm"
    return "other"


def _stats(values: np.ndarray) -> dict:
    """Min, median, max and max/min of positive values."""
    values = values[values > 0]
    if len(values) == 0:
        return {"count": 0}
    low, high = float(values.min()), float(values.max())
    return {
        "count": len(values),
        "min": low,
        "median": float(np.median(values)),
        "max": high,
        "max_over_min": high / low,
    }


def row_norms(system: FrameSystem) -> dict[str, dict]:
    """Statistics of the weighted row norms ``|w_r a_r|`` of each family.

    Parameters
    ----------
    system : FrameSystem
        The system.

    Returns
    -------
    dict
        For each family: the statistics of the norms (rows with norm 0 left out) and
        ``rows``, the number of rows of the family.
    """
    norms: dict[str, list] = {f: [] for f in FAMILIES}
    rows = dict.fromkeys(FAMILIES, 0)
    for name, block in system.blocks.items():
        f = family(name)
        squares = np.asarray(block.matrix.multiply(block.matrix).sum(axis=1)).reshape(-1)
        norms[f].append(np.abs(block.w) * np.sqrt(squares))
        rows[f] += block.matrix.shape[0]
    result = {}
    for f in FAMILIES:
        if rows[f] == 0:
            continue
        result[f] = {"rows": rows[f], **_stats(np.concatenate(norms[f]))}
    return result


def diagonal_spread(n: sparse.spmatrix) -> dict:
    """Statistics of the positive diagonal of a matrix.

    Parameters
    ----------
    n : scipy.sparse.spmatrix
        The matrix.

    Returns
    -------
    dict
        ``min``, ``median``, ``max`` and ``max_over_min`` of the diagonal values > 0.
    """
    return _stats(np.asarray(n.diagonal()))


def column_scale(n: sparse.spmatrix) -> np.ndarray:
    """Diagonal of the column scaling ``S`` of the Python solve.

    The Python solve adds the ridge rows before the scaling, so ``S = diag(N)^-1/2`` with
    ``N`` the normal matrix with the ridge. A column with norm 0 gets the factor 1.
    """
    d = np.asarray(n.diagonal(), dtype=float)
    scale = np.ones_like(d)
    scale[d > 0] = 1.0 / np.sqrt(d[d > 0])
    return scale


def jacobi(n: sparse.spmatrix) -> Callable[[np.ndarray], np.ndarray]:
    """Make the Jacobi preconditioner ``r -> r / d``, with ``d <= 0`` replaced by 1."""
    d = np.asarray(n.diagonal(), dtype=float).copy()
    d[d <= 0] = 1.0
    return lambda r: r / d


def pcg(
    n: sparse.spmatrix,
    rhs: np.ndarray,
    apply_m: Callable[[np.ndarray], np.ndarray],
    rtol: float = RTOL,
    atol: float = 0.0,
    maxiter: int | None = None,
    stop_scale: np.ndarray | None = None,
) -> PcgResult:
    """Preconditioned conjugate gradients that keeps the CG coefficients.

    The stop rule is ``|r| <= max(rtol * |rhs|, atol)``, the rule of
    ``_solver_strategy._set_cg_tolerances``. With ``stop_scale`` the rule uses the scaled
    norms ``|S r|`` and ``|S rhs|``.

    Parameters
    ----------
    n : scipy.sparse.spmatrix
        The matrix.
    rhs : numpy.ndarray
        The right side.
    apply_m : callable
        ``apply_m(r) -> z``, the preconditioner.
    rtol, atol : float
        The tolerances of the stop rule.
    maxiter : int, optional
        The step limit. The default is ``10 * len(rhs)``.
    stop_scale : numpy.ndarray, optional
        The diagonal of ``S``, for the stop norms. The default None means the plain norm.
        The Python solve runs CG on the column scaled system ``S N S y = S rhs``, whose
        residual is ``S r``.

    Returns
    -------
    PcgResult
        The result. ``lambda_min`` and ``lambda_max`` come from the Lanczos matrix of the
        CG steps.
    """
    maxiter = 10 * len(rhs) if maxiter is None else maxiter
    scale = np.ones_like(rhs) if stop_scale is None else np.asarray(stop_scale)
    limit = max(rtol * float(np.linalg.norm(scale * rhs)), atol)
    started = perf_counter()
    x = np.zeros_like(rhs)
    r = rhs.copy()
    diagonal: list = []
    off_diagonal: list = []
    iterations = 0
    converged = float(np.linalg.norm(scale * r)) <= limit
    z = apply_m(r)
    p = z.copy()
    rz = float(r @ z)
    alpha_prev = beta = 0.0
    while not converged and iterations < maxiter:
        q = n @ p
        alpha = rz / float(p @ q)
        x += alpha * p
        r -= alpha * q
        iterations += 1
        diagonal.append(1.0 / alpha + (beta / alpha_prev if iterations > 1 else 0.0))
        if float(np.linalg.norm(scale * r)) <= limit:
            converged = True
            break
        z = apply_m(r)
        rz_new = float(r @ z)
        beta = rz_new / rz
        off_diagonal.append(float(np.sqrt(beta) / alpha))
        p = z + beta * p
        rz = rz_new
        alpha_prev = alpha
    seconds = perf_counter() - started
    lambda_min, lambda_max = _extreme_eigenvalues(diagonal, off_diagonal)
    return PcgResult(
        x=x,
        iterations=iterations,
        converged=converged,
        seconds=seconds,
        lambda_min=lambda_min,
        lambda_max=lambda_max,
        kappa=lambda_max / lambda_min if lambda_min > 0 else float("inf"),
        residual=float(np.linalg.norm(scale * r)),
        stop_limit=limit,
    )


def _extreme_eigenvalues(diagonal: list, off_diagonal: list) -> tuple[float, float]:
    """Smallest and largest eigenvalue of the Lanczos matrix of the CG steps."""
    if len(diagonal) == 0:
        return float("nan"), float("nan")
    if len(diagonal) == 1:
        return float(diagonal[0]), float(diagonal[0])
    d = np.asarray(diagonal)
    e = np.asarray(off_diagonal[: len(diagonal) - 1])
    last = len(d) - 1
    low = eigvalsh_tridiagonal(d, e, select="i", select_range=(0, 0))[0]
    high = eigvalsh_tridiagonal(d, e, select="i", select_range=(last, last))[0]
    return float(low), float(high)


def measure(case: str, method: str, out: pathlib.Path) -> int:
    """Run the ``measure`` subcommand.

    Parameters
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.
    out : pathlib.Path
        Output folder.

    Returns
    -------
    int
        0 if the self-check passes or has no reference, 1 if it fails.
    """
    results = []
    for system in frame_systems(case, method):
        n, rhs = normal(system)
        scale = column_scale(n)
        result = pcg(n, rhs, jacobi(n), rtol=RTOL, atol=system.atol, stop_scale=scale)
        print(
            f"{system.fault} c{system.coordinate}: iterations={result.iterations} "
            f"converged={result.converged} kappa={result.kappa:.4g} "
            f"seconds={result.seconds:.1f}",
            flush=True,
        )
        results.append(
            {
                "fault": system.fault,
                "coordinate": system.coordinate,
                "dof": system.dof,
                "ridge": system.ridge,
                "atol": system.atol,
                "stop_scale": "column scaling S = diag(N)^-1/2 of the Python solve",
                "row_norms": row_norms(system),
                "diagonal_spread": diagonal_spread(n),
                "jacobi": {
                    "iterations": result.iterations,
                    "converged": result.converged,
                    "seconds": result.seconds,
                    "lambda_min": result.lambda_min,
                    "lambda_max": result.lambda_max,
                    "kappa": result.kappa,
                },
            }
        )
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"measure__{case}__{method}.json"
    path.write_text(json.dumps({"case": case, "method": method, "systems": results}, indent=1))
    print(f"wrote {path}")
    return _self_check(case, method, results)


def _self_check(case: str, method: str, results: list) -> int:
    """Compare the Jacobi iterations with the Python counts of spec 029."""
    reference = REFERENCE_ITERATIONS.get((case, method))
    if reference is None:
        print(f"self-check: no reference counts for {case} {method}")
        return 0
    failed = False
    for item in results:
        expected = reference[SOLVE_ORDER.index(item["coordinate"])]
        got = item["jacobi"]["iterations"]
        difference = abs(got - expected) / expected
        ok = difference <= CHECK_TOLERANCE
        failed = failed or not ok
        print(
            f"self-check c{item['coordinate']}: {got} against {expected} "
            f"({100 * difference:.1f} %) {'ok' if ok else 'FAIL'}"
        )
    return 1 if failed else 0


def split_variant(name: str) -> tuple[str, str | None]:
    """Split a variant name into a preconditioner and a system variant.

    A name has the form ``<preconditioner>``, ``<system variant>`` or
    ``<preconditioner>+<system variant>``. A system variant alone uses Jacobi.

    Parameters
    ----------
    name : str
        Name of the variant.

    Returns
    -------
    tuple
        The preconditioner name and the system variant name. The system variant is None
        for a preconditioner variant.

    Raises
    ------
    ValueError
        If a part of the name is not known.
    """
    preconditioner, _, system = name.rpartition("+")
    if not preconditioner and name in PRECONDITIONERS:
        return name, None
    if not preconditioner:
        preconditioner = "jacobi"
    if preconditioner not in PRECONDITIONERS or not SYSTEM_VARIANT.fullmatch(system):
        raise ValueError(f"unknown variant {name!r}")
    return preconditioner, system


def _variant_name(text: str) -> str:
    """Check a variant name of the command line."""
    try:
        split_variant(text)
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error
    return text


def _variant_weights(system: FrameSystem, name: str) -> tuple[dict[str, np.ndarray] | None, dict]:
    """Make the row weights of a system variant.

    Parameters
    ----------
    system : FrameSystem
        The system. For the variants with boundary rows, the system must have the
        boundary blocks in ``blocks`` (see ``_variant_system``).
    name : str
        Name of the variant: ``equilibrate``, ``reg_x*``, ``steep_x*``,
        ``steep_adaptive[_g*]``, ``steep_boundary[_x*]`` or ``steep_adaptive_boundary[_g*]``.

    Returns
    -------
    tuple
        The new row weights of the changed blocks (None if the variant keeps the
        weights) and a dict of facts about the weights.
    """
    if name == "equilibrate":
        norms = {}
        for block_name, block in system.blocks.items():
            squares = np.asarray(block.matrix.multiply(block.matrix).sum(axis=1)).reshape(-1)
            norms[block_name] = np.sqrt(squares)
        median = {}
        for f in FAMILIES:
            found = [norms[k] for k in system.blocks if family(k) == f]
            if found:
                values = np.concatenate(found)
                values = values[values > 0]
                median[f] = float(np.median(values)) if len(values) else 1.0
        weights = {}
        for block_name, block in system.blocks.items():
            a = norms[block_name]
            w = block.w.copy()
            ok = a > 0
            w[ok] = block.w[ok] * median[family(block_name)] / a[ok]
            weights[block_name] = w
        return weights, {}
    adaptive = re.fullmatch(r"steep_adaptive(?:_boundary)?(?:_g([0-9.]+))?(?:_d([0-9.]+))?", name)
    if adaptive:
        d0 = float(adaptive.group(2)) if adaptive.group(2) else None
        return _adaptive_weights(system, float(adaptive.group(1) or 10.0), d0)
    if name.startswith("steep_boundary"):
        factor = float(name.split("_x")[1]) if "_x" in name else 1.0
        if factor == 1.0:
            return None, {}
        chosen = [k for k in system.blocks if k.startswith("gradsteepness_")]
        return {k: system.blocks[k].w * factor for k in chosen}, {}
    if name.startswith(("reg_x", "steep_x")):
        factor = float(name.split("_x")[1])
        if name.startswith("reg_x"):
            chosen = [k for k in system.blocks if family(k) == "regularisation"]
        else:
            chosen = [k for k in system.blocks if k.startswith("gradsteepness_")]
        return {k: system.blocks[k].w * factor for k in chosen}, {}
    return None, {}


def _variant_system(system: FrameSystem, name: str) -> FrameSystem:
    """Return the system of a variant. The boundary variants add the boundary rows."""
    if "boundary" not in name:
        return system
    if not system.extra_blocks:
        raise ValueError("the system has no boundary steepness rows (use --save-systems)")
    return replace(system, blocks={**system.blocks, **system.extra_blocks})


def _adaptive_weights(
    system: FrameSystem, gain: float, d0_absolute: float | None = None
) -> tuple[dict[str, np.ndarray], dict]:
    """Make the adaptive steepness weights.

    The rule uses only the rows of the system. Each steepness row is one element. The
    nodes of an element are the columns that are not zero in the steepness rows of the
    element. ``D_data`` is the diagonal of ``sum A^T W^2 A`` of the blocks that are not
    of the family regularisation. ``D_reg`` is the same for the regularisation blocks of
    the system. For each element, ``d`` is the mean of ``D_data`` over its nodes divided
    by the mean of ``D_reg`` over its nodes (0 if that mean is 0). ``d`` is then
    smoothed once: the mean of ``d`` over the element and the elements that share at
    least one node with it. ``d0`` is the constant ``d0_absolute`` if it is given.
    Otherwise it is the median of the smoothed ``d`` over the elements with ``d > 0``. The factor of the element is ``1 + (gain - 1) / (1 + d / d0)``. If
    all ``d`` are 0, the factor is ``gain``. The factor multiplies the weight of the
    steepness rows of the element.

    Parameters
    ----------
    system : FrameSystem
        The system with its steepness blocks.
    gain : float
        The largest factor.
    d0_absolute : float, optional
        An absolute value of ``d0``. The default None means the median of the system.

    Returns
    -------
    tuple
        The new weights of the steepness blocks and a dict with ``d0``, ``d0_kind``
        (``absolute`` or ``median``), the number of elements, the fractions of elements
        with a factor above ``0.9 * gain``, below ``1.1`` and in between, and the
        percentiles of ``d`` and of the factor.
    """
    inner = sorted(k for k in system.blocks if re.fullmatch(r"gradsteepness_\d+", k))
    boundary = sorted(k for k in system.blocks if re.fullmatch(r"gradsteepness_boundary_\d+", k))
    patterns, groups = [], []
    for names in (inner, boundary):
        if not names:
            continue
        rows = {system.blocks[k].matrix.shape[0] for k in names}
        if len(rows) != 1:
            raise ValueError("the steepness blocks have different row counts")
        union = sum(abs(system.blocks[k].matrix).sign() for k in names)
        patterns.append(union.sign())
        groups.append((names, rows.pop()))
    if not groups:
        return {}, {"elements": 0}
    nodes = sparse.vstack(patterns, format="csr")

    def diagonal(selected: list) -> np.ndarray:
        total = np.zeros(system.dof)
        for k in selected:
            block = system.blocks[k]
            total += np.asarray(block.matrix.multiply(block.matrix).T @ block.w**2).reshape(-1)
        return total

    reg = [k for k in system.blocks if family(k) == "regularisation"]
    data = [k for k in system.blocks if family(k) != "regularisation"]
    count = np.asarray(nodes.sum(axis=1)).reshape(-1)
    safe = np.where(count > 0, count, 1.0)
    mean_data = (nodes @ diagonal(data)) / safe
    mean_reg = (nodes @ diagonal(reg)) / safe
    density = np.where(mean_reg > 0, mean_data / np.where(mean_reg > 0, mean_reg, 1.0), 0.0)
    share = (nodes @ nodes.T).tocsr()
    share.data[:] = 1.0
    density = (share @ density) / np.asarray(share.sum(axis=1)).reshape(-1)
    positive = density > 0
    if d0_absolute is not None:
        d0 = d0_absolute
        factor = 1.0 + (gain - 1.0) / (1.0 + density / d0)
    elif positive.any():
        d0 = float(np.median(density[positive]))
        factor = 1.0 + (gain - 1.0) / (1.0 + density / d0)
    else:
        d0 = 0.0
        factor = np.full(len(density), gain)
    weights, start = {}, 0
    for names, rows in groups:
        for k in names:
            weights[k] = system.blocks[k].w * factor[start : start + rows]
        start += rows
    high = float(np.mean(factor > 0.9 * gain))
    low = float(np.mean(factor < 1.1))
    return weights, {
        "d0": d0,
        "d0_kind": "absolute" if d0_absolute is not None else "median",
        "elements": len(factor),
        "gain": gain,
        "fraction_above_0.9_gain": high,
        "fraction_below_1.1": low,
        "fraction_between": 1.0 - high - low,
        "factor_percentiles_0_5_25_50_75_95_100": [
            float(v) for v in np.percentile(factor, [0, 5, 25, 50, 75, 95, 100])
        ],
        "density_percentiles_0_5_25_50_75_95_100": [
            float(v) for v in np.percentile(density, [0, 5, 25, 50, 75, 95, 100])
        ],
    }


def _preconditioner_variant(name: str, n: sparse.csr_matrix) -> Callable[[np.ndarray], np.ndarray]:
    """Make the preconditioner of a variant.

    Parameters
    ----------
    name : str
        Name of the variant.
    n : scipy.sparse.csr_matrix
        The normal matrix.

    Returns
    -------
    callable
        ``apply_m(r) -> z``. System variants use Jacobi.
    """
    from loop_interpolation._preconditioner import ic0_operator, ssor_operator

    if name.startswith("ssor_"):
        return ssor_operator(n, float(name.split("_")[1])).matvec
    if name == "ic0":
        return ic0_operator(n).matvec
    return jacobi(n)


@contextlib.contextmanager
def _measure_factors_off() -> Iterator[None]:
    """Set the measure factors of the element and face weights to 1.

    The interpolators call ``element_volume_factors`` and ``face_area_factors`` from
    their module names. The context manager replaces these names and then sets them back.
    """
    from loop_interpolation import _p1interpolator, _p2interpolator

    def element_ones(support: object, elements: np.ndarray | None = None) -> np.ndarray:
        count = support.n_elements if elements is None else len(elements)
        return np.ones(count)

    def face_ones(support: object) -> np.ndarray:
        return np.ones(len(support.shared_element_size))

    modules = (_p1interpolator, _p2interpolator)
    saved = [(m, m.element_volume_factors, m.face_area_factors) for m in modules]
    for m in modules:
        m.element_volume_factors = element_ones
        m.face_area_factors = face_ones
    try:
        yield
    finally:
        for m, volume, area in saved:
            m.element_volume_factors = volume
            m.face_area_factors = area


#: The largest memory of the direct solve, in bytes.
DIRECT_MEMORY_LIMIT = 8 * 1024**3
#: The longest time of the direct solve, in seconds.
DIRECT_TIME_LIMIT = 1800


def _peak_memory_mb() -> float:
    """Return the peak resident memory of this process, in megabytes."""
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024


def _direct_child(n: sparse.csr_matrix, rhs: np.ndarray, path: str, pipe: object) -> None:
    """Solve ``N x = rhs`` with a sparse LU in a child process and send the result.

    The child process has a memory limit. The function sends the seconds, the peak memory
    and the scaled residual, or the error text. It saves ``x`` in ``path``.
    """
    try:
        resource.setrlimit(resource.RLIMIT_AS, (DIRECT_MEMORY_LIMIT, DIRECT_MEMORY_LIMIT))
        started = perf_counter()
        lu = splu(
            n.tocsc(),
            permc_spec="MMD_AT_PLUS_A",
            diag_pivot_thresh=0.0,
            options={"SymmetricMode": True},
        )
        x = lu.solve(rhs)
        for _ in range(2):
            x = x + lu.solve(rhs - n @ x)
        seconds = perf_counter() - started
        scale = column_scale(n)
        residual = float(np.linalg.norm(scale * (rhs - n @ x)) / np.linalg.norm(scale * rhs))
        np.save(path, x)
        pipe.send({"seconds": seconds, "peak_mb": _peak_memory_mb(), "residual": residual})
    except (MemoryError, RuntimeError, ValueError) as error:
        pipe.send({"error": f"{type(error).__name__}: {error}"})


def reference_solution(n: sparse.csr_matrix, rhs: np.ndarray, atol: float) -> tuple:
    """Solve a system for the reference ``x_ref``.

    The function tries a sparse direct solve with a memory limit of 8 GB and a time
    limit of 30 minutes. If the direct solve fails, it uses CG with the IC(0)
    preconditioner and ``rtol`` 1e-14, with no step limit.

    Parameters
    ----------
    n : scipy.sparse.csr_matrix
        The normal matrix.
    rhs : numpy.ndarray
        The right side.
    atol : float
        The absolute tolerance of the system. The CG fallback does not use it.

    Returns
    -------
    tuple
        ``x_ref`` and a dict with ``reference`` (``direct`` or ``ic0_rtol_1e-14``),
        ``seconds``, ``peak_mb``, ``residual`` and, after a failure, ``direct_error``.
    """
    import tempfile

    from loop_interpolation._preconditioner import ic0_operator

    context = multiprocessing.get_context("fork")
    with tempfile.TemporaryDirectory() as folder:
        path = str(pathlib.Path(folder) / "x.npy")
        receiver, sender = context.Pipe(duplex=False)
        child = context.Process(target=_direct_child, args=(n, rhs, path, sender))
        child.start()
        sender.close()
        if receiver.poll(DIRECT_TIME_LIMIT):
            try:
                answer = receiver.recv()
            except EOFError:
                answer = {"error": "the direct solve ended with no result"}
        else:
            answer = {"error": f"the direct solve took more than {DIRECT_TIME_LIMIT} s"}
        if child.is_alive():
            child.terminate()
        child.join()
        if "error" not in answer:
            x = np.load(path)
            return x, {"reference": "direct", **answer}
    started = perf_counter()
    scale = column_scale(n)
    run = pcg(n, rhs, ic0_operator(n).matvec, rtol=1e-14, atol=0.0, stop_scale=scale)
    return run.x, {
        "reference": "ic0_rtol_1e-14",
        "seconds": perf_counter() - started,
        "peak_mb": _peak_memory_mb(),
        "residual": run.residual / float(np.linalg.norm(scale * rhs)),
        "iterations": run.iterations,
        "direct_error": answer["error"],
    }


def _relative_change(x: np.ndarray, x_ref: np.ndarray) -> float:
    """Return ``max|x - x_ref| / (max x_ref - min x_ref)``."""
    return float(np.max(np.abs(x - x_ref)) / (x_ref.max() - x_ref.min()))


def save_systems(case: str, method: str, folder: pathlib.Path, coordinates: tuple) -> None:
    """Build the systems of a case and save them with their references.

    The function builds the case twice: with the standard measure factors (set
    ``base``) and with the factors set to 1 (set ``no_measure``). It saves the blocks as
    ``scipy.sparse`` npz files, the vectors as an npz file and the data of the systems
    in ``index.json``. No pickle is used.

    Parameters
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.
    folder : pathlib.Path
        Output folder.
    coordinates : tuple of int
        The coordinates to save.
    """
    folder.mkdir(parents=True, exist_ok=True)
    index: dict = {"case": case, "method": method, "sets": {}}
    for set_name in ("base", "no_measure"):
        if set_name == "no_measure":
            with _measure_factors_off():
                systems = frame_systems(case, method)
        else:
            systems = frame_systems(case, method, boundary=True)
        entries = []
        for system in systems:
            if system.coordinate not in coordinates:
                continue
            key = f"{set_name}__{system.fault}__c{system.coordinate}"
            names = list(system.blocks)
            vectors = {}
            for i, name in enumerate(names):
                block = system.blocks[name]
                sparse.save_npz(folder / f"{key}__block{i}.npz", block.matrix)
                vectors[f"b{i}"] = block.b
                vectors[f"w{i}"] = block.w
            extra = list(system.extra_blocks)
            for i, name in enumerate(extra):
                block = system.extra_blocks[name]
                sparse.save_npz(folder / f"{key}__extra{i}.npz", block.matrix)
                vectors[f"eb{i}"] = block.b
                vectors[f"ew{i}"] = block.w
            n, rhs = normal(system)
            x_ref, info = reference_solution(n, rhs, system.atol)
            vectors["x_ref"] = x_ref
            np.savez(folder / f"{key}__vectors.npz", **vectors)
            print(f"saved {key}: {info}", flush=True)
            entries.append(
                {
                    "key": key,
                    "fault": system.fault,
                    "coordinate": system.coordinate,
                    "ridge": system.ridge,
                    "dof": system.dof,
                    "atol": system.atol,
                    "blocks": names,
                    "extra_blocks": extra,
                    "extra_rows": {k: int(system.extra_blocks[k].matrix.shape[0]) for k in extra},
                    "reference": info,
                }
            )
        index["sets"][set_name] = entries
        (folder / "index.json").write_text(json.dumps(index, indent=1))


def load_systems(folder: pathlib.Path, set_name: str) -> tuple[list[FrameSystem], dict, dict]:
    """Read the systems of one set from a folder made by ``save_systems``.

    Parameters
    ----------
    folder : pathlib.Path
        The folder.
    set_name : str
        ``base`` or ``no_measure``.

    Returns
    -------
    tuple
        The list of systems, the references ``x_ref`` by coordinate and the information
        on the references by coordinate.
    """
    index = json.loads((folder / "index.json").read_text())
    systems, references, infos = [], {}, {}
    for entry in index["sets"][set_name]:
        vectors = np.load(folder / f"{entry['key']}__vectors.npz")
        blocks = {
            name: Block(
                matrix=sparse.load_npz(folder / f"{entry['key']}__block{i}.npz").tocsr(),
                b=vectors[f"b{i}"],
                w=vectors[f"w{i}"],
            )
            for i, name in enumerate(entry["blocks"])
        }
        extra = {
            name: Block(
                matrix=sparse.load_npz(folder / f"{entry['key']}__extra{i}.npz").tocsr(),
                b=vectors[f"eb{i}"],
                w=vectors[f"ew{i}"],
            )
            for i, name in enumerate(entry.get("extra_blocks", []))
        }
        systems.append(
            FrameSystem(
                case=index["case"],
                method=index["method"],
                coordinate=entry["coordinate"],
                blocks=blocks,
                ridge=entry["ridge"],
                dof=entry["dof"],
                fault=entry["fault"],
                atol=entry["atol"],
                extra_blocks=extra,
            )
        )
        references[entry["coordinate"]] = vectors["x_ref"]
        infos[entry["coordinate"]] = entry["reference"]
    return systems, references, infos


def _own_error(
    x: np.ndarray,
    n: sparse.csr_matrix,
    rhs: np.ndarray,
    system: FrameSystem,
    system_name: str,
    coordinate: int,
    own_references: dict[int, np.ndarray] | None,
    own_info: dict | None,
    own_cache: dict,
) -> dict:
    """Make the fields of the error against the reference of the own system.

    The function uses a saved reference if there is one. Otherwise it solves ``N`` of the
    variant with ``reference_solution`` and keeps the solution in ``own_cache``. If the
    solve fails, the field ``ref_error_own`` has the error text.

    Parameters
    ----------
    x : numpy.ndarray
        The solution of the variant.
    n : scipy.sparse.csr_matrix
        The normal matrix of the variant.
    rhs : numpy.ndarray
        The right side of the variant.
    system : FrameSystem
        The system of the variant.
    system_name : str
        Name of the system variant.
    coordinate : int
        The coordinate.
    own_references : dict of int to numpy.ndarray or None
        The saved references of the system variant.
    own_info : dict or None
        Information on the saved references.
    own_cache : dict
        The references of earlier variants.

    Returns
    -------
    dict
        ``ref_error_own``, ``ref_seconds_own`` and ``reference_own``.
    """
    key = (system_name, coordinate)
    try:
        if own_references is not None and coordinate in own_references:
            info = (own_info or {}).get(coordinate, {})
            own_cache[key] = (own_references[coordinate], info)
        if key not in own_cache:
            x_own, info = reference_solution(n, rhs, system.atol)
            own_cache[key] = (x_own, info)
        x_own, info = own_cache[key]
        return {
            "ref_error_own": _relative_change(x, x_own),
            "ref_seconds_own": info.get("seconds"),
            "reference_own": info.get("reference"),
        }
    except (MemoryError, RuntimeError, ValueError, np.linalg.LinAlgError) as error:
        return {"ref_error_own": f"{type(error).__name__}: {error}"}


def _run_variant(
    name: str,
    systems: list[FrameSystem],
    references: dict[int, np.ndarray],
    reference_systems: list[FrameSystem],
    infos: dict,
    maxiter: int | None = None,
    own_references: dict[int, np.ndarray] | None = None,
    own_info: dict | None = None,
    own_cache: dict | None = None,
) -> dict:
    """Run one variant on each system.

    Parameters
    ----------
    name : str
        Name of the variant: a preconditioner, a system variant or both with ``+``.
    systems : list of FrameSystem
        The systems of the variant, one for each coordinate.
    references : dict of int to numpy.ndarray
        The reference solutions of the base systems by coordinate. If a coordinate has
        none, this function solves the base system with Jacobi and adds the solution.
    reference_systems : list of FrameSystem
        The base systems, for the Jacobi solutions.
    infos : dict
        Information on the references by coordinate. This function adds ``jacobi``.
    maxiter : int, optional
        The step limit of each coordinate. The default is ``10 * dof``.
    own_references : dict of int to numpy.ndarray, optional
        The saved references of the systems of this variant (``no_measure``).
    own_info : dict, optional
        Information on ``own_references`` by coordinate.
    own_cache : dict, optional
        The own references of earlier variants, by system variant and coordinate. A
        system variant that has no saved reference gets a direct solve of its own ``N``.

    Returns
    -------
    dict
        For each coordinate: ``iterations``, ``converged``, ``seconds``,
        ``setup_seconds``, ``kappa``, ``residual``, ``stop_limit``, ``reference``,
        ``ref_error`` and ``frame_change`` (the same value: the change against the
        reference of the base system). A system variant also has ``ref_error_own`` (the
        error against a direct solve of its own ``N``), ``ref_seconds_own`` and
        ``reference_own``. A failed coordinate has ``error``.
    """
    preconditioner, system_name = split_variant(name)
    own_cache = {} if own_cache is None else own_cache
    result: dict = {}
    for system, base in zip(systems, reference_systems):
        c = system.coordinate
        try:
            setup_started = perf_counter()
            if system_name:
                system = _variant_system(system, system_name)
                weights, facts = _variant_weights(system, system_name)
            else:
                weights, facts = None, {}
            n, rhs = normal(system, weights)
            apply_m = _preconditioner_variant(preconditioner, n)
            setup_seconds = perf_counter() - setup_started
            scale = column_scale(n)
            run = pcg(
                n, rhs, apply_m, rtol=RTOL, atol=system.atol, maxiter=maxiter, stop_scale=scale
            )
            if c not in references and name == "jacobi" and maxiter is None:
                references[c] = run.x
                infos[c] = {"reference": "jacobi"}
            if c not in references:
                n0, rhs0 = normal(base)
                reference = pcg(
                    n0, rhs0, jacobi(n0), rtol=RTOL, atol=base.atol, stop_scale=column_scale(n0)
                )
                references[c] = reference.x
                infos[c] = {"reference": "jacobi"}
            change = _relative_change(run.x, references[c])
            entry = {
                "iterations": run.iterations,
                "converged": run.converged,
                "seconds": run.seconds,
                "setup_seconds": setup_seconds,
                "kappa": run.kappa,
                "residual": run.residual,
                "stop_limit": run.stop_limit,
                "reference": infos[c]["reference"],
                "ref_error": change,
                "frame_change": change,
            }
            if facts:
                entry["weight_facts"] = facts
            if system_name is not None:
                entry.update(
                    _own_error(
                        run.x, n, rhs, system, system_name, c, own_references, own_info, own_cache
                    )
                )
            result[str(c)] = entry
        except (MemoryError, RuntimeError, ValueError, np.linalg.LinAlgError) as error:
            result[str(c)] = {"error": f"{type(error).__name__}: {error}"}
        print(f"{name} c{c}: {result[str(c)]}", flush=True)
    return result


def variants(
    case: str,
    method: str,
    out: pathlib.Path | None,
    only: list | None = None,
    coordinates: tuple = (0, 1, 2),
    maxiter: int | None = None,
    save_dir: pathlib.Path | None = None,
    load_dir: pathlib.Path | None = None,
) -> int:
    """Run the ``variants`` subcommand.

    The script writes the output file after each variant. The ``frame_change`` of a
    variant is the change against the reference ``x_ref`` of the base system. With
    ``load_dir`` the reference is the direct solve of ``save_systems``. Without it, the
    reference is the Jacobi solution and the script solves it when it needs it.

    Parameters
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.
    out : pathlib.Path or None
        Output folder. None is allowed only with ``save_dir``.
    only : list of str, optional
        The variants to run. The default is all.
    coordinates : tuple of int
        The coordinates to run.
    maxiter : int, optional
        The step limit of each coordinate. The default is ``10 * dof``.
    save_dir : pathlib.Path, optional
        If set, save the systems and the references in this folder and stop.
    load_dir : pathlib.Path, optional
        If set, read the systems from this folder and do not build the case.

    Returns
    -------
    int
        0.
    """
    if save_dir is not None:
        save_systems(case, method, save_dir, coordinates)
        return 0
    names = list(VARIANTS) if only is None else list(only)
    own_cache: dict = {}
    if load_dir is not None:
        reference, references, infos = load_systems(load_dir, "base")
        reference = [s for s in reference if s.coordinate in coordinates]
    else:
        reference = [s for s in frame_systems(case, method) if s.coordinate in coordinates]
        references, infos = {}, {}
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"variants__{case}.json"
    results: dict = {}
    for name in names:
        system_name = split_variant(name)[1]
        own_references = own_info = None
        if system_name == "no_measure" and load_dir is not None:
            systems, own_references, own_info = load_systems(load_dir, "no_measure")
            systems = [s for s in systems if s.coordinate in coordinates]
        elif system_name == "no_measure":
            with _measure_factors_off():
                systems = [s for s in frame_systems(case, method) if s.coordinate in coordinates]
        else:
            systems = reference
        results[name] = _run_variant(
            name,
            systems,
            references,
            reference,
            infos,
            maxiter,
            own_references,
            own_info,
            own_cache,
        )
        path.write_text(json.dumps(results, indent=1))
        print(f"wrote {path}", flush=True)
    return 0


def main(argv: list | None = None) -> int:
    """Run the study script.

    Parameters
    ----------
    argv : list, optional
        The arguments. The default is ``sys.argv[1:]``.

    Returns
    -------
    int
        The exit code.
    """
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    measure_parser = commands.add_parser("measure", help="Jacobi CG on each coordinate")
    measure_parser.add_argument("--case", required=True, choices=CASES)
    measure_parser.add_argument("--method", required=True, choices=("PLI", "P2"))
    measure_parser.add_argument("--out", required=True, type=pathlib.Path)
    variants_parser = commands.add_parser("variants", help="one change at a time")
    variants_parser.add_argument("--case", required=True, choices=CASES)
    variants_parser.add_argument("--method", default="P2", choices=("PLI", "P2"))
    variants_parser.add_argument("--out", type=pathlib.Path)
    variants_parser.add_argument("--only", nargs="+", type=_variant_name)
    variants_parser.add_argument("--coordinates", nargs="+", type=int, default=[0, 1, 2])
    variants_parser.add_argument("--maxiter", type=int, help="step limit of each coordinate")
    variants_parser.add_argument("--save-systems", type=pathlib.Path, metavar="DIR")
    variants_parser.add_argument("--load-systems", type=pathlib.Path, metavar="DIR")
    args = parser.parse_args(argv)
    if args.command == "measure":
        return measure(args.case, args.method, args.out)
    if args.command == "variants":
        if args.out is None and args.save_systems is None:
            parser.error("variants needs --out, or --save-systems")
        return variants(
            args.case,
            args.method,
            args.out,
            args.only,
            tuple(args.coordinates),
            args.maxiter,
            args.save_systems,
            args.load_systems,
        )
    return 2


if __name__ == "__main__":
    sys.exit(main())
