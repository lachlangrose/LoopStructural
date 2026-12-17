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

The output file is ``measure__{case}__{method}.json``. A later task adds the ``variants``
subcommand. The functions ``frame_systems``, ``normal`` and ``pcg`` are made for that use.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import pathlib
import sys
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from time import perf_counter

import numpy as np
from scipy import sparse
from scipy.linalg import eigvalsh_tridiagonal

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
    """

    case: str
    method: str
    coordinate: int
    blocks: dict[str, Block]
    ridge: float
    dof: int
    fault: str = ""
    atol: float = 0.0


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
    """

    x: np.ndarray
    iterations: int
    converged: bool
    seconds: float
    lambda_min: float
    lambda_max: float
    kappa: float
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


def frame_systems(case: str, method: str) -> list[FrameSystem]:
    """Build a case and read the systems of the coordinates of its fault frames.

    Parameters
    ----------
    case : str
        Name of the case.
    method : str
        ``PLI`` or ``P2``.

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
    args = parser.parse_args(argv)
    if args.command == "measure":
        return measure(args.case, args.method, args.out)
    return 2


if __name__ == "__main__":
    sys.exit(main())
