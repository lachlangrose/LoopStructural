"""Tests for the SSOR and IC(0) preconditioners."""

from __future__ import annotations

import numpy as np
import pytest
from loop_interpolation._preconditioner import ic0_operator, ssor_operator
from scipy import sparse


def _tridiagonal() -> sparse.csr_matrix:
    return sparse.csr_matrix(
        np.array(
            [
                [4.0, 1.0, 0.0, 0.0],
                [1.0, 4.0, 1.0, 0.0],
                [0.0, 1.0, 4.0, 1.0],
                [0.0, 0.0, 1.0, 4.0],
            ]
        )
    )


def test_ssor_matches_rust_hand_value() -> None:
    """With omega 1, SSOR is the symmetric Gauss-Seidel preconditioner."""
    N = _tridiagonal()
    r = np.array([1.0, 2.0, 3.0, 4.0])
    dense = N.toarray()
    lower = np.tril(dense, -1)
    diag = np.diag(np.diag(dense))
    first = lower + diag
    m = first @ np.linalg.inv(diag) @ first.T
    expected_dense = np.linalg.solve(m, r)
    expected = np.array([0.16754150390625, 0.329833984375, 0.4306640625, 0.83984375])
    np.testing.assert_allclose(expected, expected_dense, rtol=1e-12)
    np.testing.assert_allclose(ssor_operator(N, 1.0).matvec(r), expected, rtol=1e-12)


def test_ssor_omega_not_one() -> None:
    """The operator matches the dense formula for omega 1.5."""
    N = _tridiagonal()
    omega = 1.5
    r = np.array([1.0, -2.0, 3.0, 0.5])
    dense = N.toarray()
    first = np.diag(np.diag(dense)) / omega + np.tril(dense, -1)
    d = np.diag(np.diag(dense)) / omega
    m = first @ np.linalg.inv(d) @ first.T * omega / (2.0 - omega)
    np.testing.assert_allclose(ssor_operator(N, omega).matvec(r), np.linalg.solve(m, r), rtol=1e-12)


def test_ic0_tridiagonal_exact() -> None:
    """IC(0) of a tridiagonal SPD matrix is its Cholesky factor."""
    N = _tridiagonal()
    r = np.array([1.0, 2.0, 3.0, 4.0])
    np.testing.assert_allclose(
        ic0_operator(N).matvec(r), np.linalg.solve(N.toarray(), r), rtol=1e-12
    )


def test_ic0_shift_rule_gives_a_factor() -> None:
    """A zero pivot gives a shifted factor, not an error."""
    N = sparse.csr_matrix(np.array([[1.0, 1.0, 0.0], [1.0, 1.0, 0.1], [0.0, 0.1, 2.0]]))
    out = ic0_operator(N).matvec(np.ones(3))
    assert np.all(np.isfinite(out))


def test_ic0_fails_when_no_shift_helps() -> None:
    """A negative diagonal raises ValueError."""
    N = sparse.csr_matrix(np.array([[-1.0, 0.0], [0.0, 1.0]]))
    with pytest.raises(ValueError, match="preconditioner"):
        ic0_operator(N)
