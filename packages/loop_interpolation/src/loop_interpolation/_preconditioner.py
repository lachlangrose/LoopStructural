"""SSOR and IC(0) preconditioners for a sparse symmetric normal matrix.

Both functions return a `LinearOperator` that applies the inverse of the
preconditioner to a vector. The Rust engine uses the same algorithms.
"""

from __future__ import annotations

import numpy as np
from scipy import sparse
from scipy.sparse.linalg import LinearOperator, splu

_PIVOT_TOLERANCE = 1e-12
_SHIFTS = (1e-3, 1e-2, 1e-1)


def _triangular_operator(
    lower: sparse.spmatrix, first_scale: np.ndarray, last_scale: np.ndarray
) -> LinearOperator:
    """Build the operator ``last_scale * T^-T (first_scale * T^-1 r)``.

    ``T`` is a lower triangular matrix. A sparse LU factorisation of ``T``
    with natural ordering and no pivoting has no fill-in. It gives fast
    forward and backward solves for each apply.

    Parameters
    ----------
    lower : scipy.sparse matrix
        Lower triangular matrix ``T`` with a non zero diagonal.
    first_scale : numpy.ndarray
        Scale vector, or a scalar array, applied between the two solves.
    last_scale : numpy.ndarray
        Scale vector, or a scalar array, applied after the second solve.

    Returns
    -------
    scipy.sparse.linalg.LinearOperator
        The operator for one apply.
    """
    n = lower.shape[0]
    factor = splu(sparse.csc_matrix(lower), permc_spec="NATURAL", diag_pivot_thresh=0.0)

    def apply(r: np.ndarray) -> np.ndarray:
        r = np.asarray(r, dtype=float).reshape(-1)
        y = factor.solve(r)
        y = y * first_scale
        z = factor.solve(y, trans="T")
        return z * last_scale

    return LinearOperator((n, n), matvec=apply, dtype=float)


def ssor_operator(N: sparse.csr_matrix, omega: float) -> LinearOperator:
    """Return the SSOR preconditioner operator.

    With ``N = L + D + L^T``, the preconditioner is
    ``M = (D/omega + L) (D/omega)^-1 (D/omega + L)^T * omega / (2 - omega)``.
    The operator applies ``M^-1``: a forward solve with ``D/omega + L``,
    a multiplication by ``D/omega``, a backward solve with
    ``(D/omega + L)^T`` and a multiplication by ``(2 - omega)/omega``.

    Parameters
    ----------
    N : scipy.sparse.csr_matrix
        Symmetric matrix with a non zero diagonal.
    omega : float
        Relaxation factor, with ``0 < omega < 2``.

    Returns
    -------
    scipy.sparse.linalg.LinearOperator
        The operator that applies ``M^-1``.

    Raises
    ------
    ValueError
        If ``omega`` is not in the open interval (0, 2).
    """
    if not 0.0 < omega < 2.0:
        raise ValueError("omega must be in the open interval (0, 2)")
    diag = N.diagonal()
    scaled_diag = diag / omega
    lower = sparse.tril(N, k=-1, format="csr") + sparse.diags(scaled_diag)
    return _triangular_operator(lower, scaled_diag, (2.0 - omega) / omega)


def _ic0_factor(N: sparse.csr_matrix, shift: float) -> sparse.csr_matrix | None:
    """Compute the IC(0) factor of ``N + shift * diag(N)``.

    Parameters
    ----------
    N : scipy.sparse.csr_matrix
        Symmetric matrix.
    shift : float
        Relative shift of the diagonal.

    Returns
    -------
    scipy.sparse.csr_matrix or None
        Lower triangular factor, or None if a pivot is too small.
    """
    n = N.shape[0]
    diag_n = N.diagonal()
    strict = sparse.tril(N, k=-1, format="csr")
    strict.sort_indices()
    indptr = strict.indptr
    indices = strict.indices
    data = strict.data.astype(float, copy=True)
    pivots = np.zeros(n)
    work = np.zeros(n)
    for i in range(n):
        start, end = indptr[i], indptr[i + 1]
        total = 0.0
        for p in range(start, end):
            j = indices[p]
            js, je = indptr[j], indptr[j + 1]
            inner = data[js:je] @ work[indices[js:je]]
            value = (data[p] - inner) / pivots[j]
            data[p] = value
            work[j] = value
            total += value * value
        pivot = diag_n[i] * (1.0 + shift) - total
        if not pivot > _PIVOT_TOLERANCE * diag_n[i]:
            return None
        pivots[i] = np.sqrt(pivot)
        work[indices[start:end]] = 0.0
    strict = sparse.csr_matrix((data, indices, indptr), shape=(n, n))
    return (strict + sparse.diags(pivots)).tocsr()


def ic0_operator(N: sparse.csr_matrix) -> LinearOperator:
    """Return the IC(0) preconditioner operator.

    The factor ``F`` is the incomplete Cholesky factor of ``N`` on the
    pattern of ``N``. The operator applies ``(F F^T)^-1``. If a pivot is not
    more than ``1e-12 * N_ii``, the factorisation restarts with
    ``N + alpha * diag(N)`` for ``alpha`` = 1e-3, 1e-2 and 1e-1 in turn.

    Parameters
    ----------
    N : scipy.sparse.csr_matrix
        Symmetric positive definite matrix.

    Returns
    -------
    scipy.sparse.linalg.LinearOperator
        The operator that applies ``(F F^T)^-1``.

    Raises
    ------
    ValueError
        If all shifts fail.
    """
    N = sparse.csr_matrix(N)
    for shift in (0.0, *_SHIFTS):
        factor = _ic0_factor(N, shift)
        if factor is not None:
            return _triangular_operator(factor, 1.0, 1.0)
    raise ValueError("preconditioner")
