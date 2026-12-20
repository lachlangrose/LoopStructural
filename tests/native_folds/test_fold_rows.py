"""Fold rows of the native model equal the rows of the Python setup (D5, D10, OP11, FR-003)."""

from __future__ import annotations

import logging
from collections.abc import Callable
from typing import Any

import numpy as np
import pytest
import scipy.sparse as sp

from LoopStructural import GeologicalModel

pytestmark = pytest.mark.usefixtures("native_fold_on")

TOL = 1e-10


def _frame_members(model: GeologicalModel, frame_name: str) -> list:
    """Build the fold frame with the Python build and return its 3 members."""
    frame = model[frame_name]
    frame.builder.up_to_date()
    return [frame[i] for i in range(3)]


def _python_blocks(
    make: Callable[[], GeologicalModel], frame: str, feature: str, arguments: dict
) -> dict[str, Any]:
    """Return ``interpolator.constraints`` after the Python setup of the folded feature."""
    model = make()
    _frame_members(model, frame)
    builder = model[feature].builder
    builder.update_build_arguments(arguments)
    setup, _, _ = builder.prepare_native_job(**builder.build_arguments)
    builder.interpolator.setup_interpolator(**setup)
    return builder.interpolator.constraints


def _native_blocks(
    make: Callable[[], GeologicalModel], frame: str, feature: str, arguments: dict
) -> dict[str, dict]:
    """Return the blocks of ``NativeModel.mesh_rows`` for the folded feature."""
    from LoopStructural.modelling.core import _native_build, _native_model

    model = make()
    members = _frame_members(model, frame)
    builder = model[feature].builder
    builder.update_build_arguments(arguments)
    state = _native_model._sync(model, members)
    job = _native_build.make_job(model[feature], state, state.native.feature_count)
    return state.native.mesh_rows(job, 1)


def _sparse(block: dict, n_columns: int) -> sp.csr_matrix:
    """Return the sparse matrix of a block of ``mesh_rows`` (duplicate entries are summed)."""
    cols, coefs = np.asarray(block["cols"]), np.asarray(block["coefs"])
    rows = np.repeat(np.arange(cols.shape[0]), cols.shape[1])
    return sp.coo_matrix((coefs.ravel(), (rows, cols.ravel())), (cols.shape[0], n_columns)).tocsr()


def _compare(native: dict[str, dict], python: dict[str, Any]) -> None:
    """Compare each native block with ``constraints[name]`` (matrix, b, w)."""
    assert native
    for name, block in native.items():
        assert name in python, name
        matrix = sp.csr_matrix(python[name]["matrix"])
        diff = _sparse(block, matrix.shape[1]) - matrix
        assert diff.nnz == 0 or abs(diff).max() <= TOL * (1 + abs(matrix).max()), name
        np.testing.assert_allclose(block["rhs"], np.asarray(python[name]["b"]), atol=TOL, rtol=TOL)
        np.testing.assert_allclose(
            block["weights"], np.asarray(python[name]["w"]), atol=TOL, rtol=TOL
        )


def _case(case_id: str, frame: str, feature: str) -> tuple[Callable, str, str]:
    from tests.model_golden.cases import get_case

    def make() -> GeologicalModel:
        model = GeologicalModel.load_recipe(get_case(case_id).recipe_path, solved_fields=False)
        model._native_model_enabled = True
        model._native_build_enabled = True
        return model

    return make, frame, feature


def _faulted_fold() -> tuple[Callable, str, str]:
    from tests.fault_evaluation.models import build_model

    return (lambda: build_model("faulted_fold")), "fold_frame", "folded_unit"


@pytest.mark.parametrize(
    "arguments",
    [
        {},
        {"fold_weights": {"sample_rule": "gauss4"}},
        {"fold_weights": {"sample_rule": "centroid"}},
    ],
    ids=["default", "gauss4", "centroid"],
)
@pytest.mark.parametrize(
    "setup",
    [
        ("an_fold", "s1", "s0"),
        ("ex_fold_3_p2_fold", "s1", "s0"),
        "faulted_fold",
    ],
    ids=["dfi", "p2", "faulted"],
)
def test_blocks_equal_python(setup, arguments):
    """Each block of ``mesh_rows`` equals the Python constraint to 1e-10."""
    if setup == "faulted_fold":
        make, frame, feature = _faulted_fold()
    else:
        make, frame, feature = _case(*setup)
    if arguments.get("fold_weights", {}).get("sample_rule") and setup[0] != "ex_fold_3_p2_fold":
        pytest.skip("sample_rule is a P2 setting")
    _compare(
        _native_blocks(make, frame, feature, arguments),
        _python_blocks(make, frame, feature, arguments),
    )


def test_zero_normalisation_gives_gradient_rows():
    """``fold_normalisation = 0`` gives a gradient block and no norm block."""
    make, frame, feature = _case("an_fold", "s1", "s0")
    arguments = {"fold_weights": {"fold_normalisation": 0.0}}
    native = _native_blocks(make, frame, feature, arguments)
    assert "gradient" in native
    assert "norm" not in native
    _compare(native, _python_blocks(make, frame, feature, arguments))


def test_correct_alignment_inverts_target(caplog):
    """``dgz_alignment="correct"`` with inverted normals inverts the target and warns."""
    make, frame, feature = _case("an_fold", "s1", "s0")
    arguments = {"fold_weights": {"dgz_alignment": "correct"}}
    # Invert the normals of the fold, so that dgz is opposite to the normal constraints.
    inverted = {**arguments, "invert_fold_norm": True}
    with caplog.at_level(logging.WARNING):
        native = _native_blocks(make, frame, feature, inverted)
    assert "Auto-correcting fold_norm sign" in caplog.text
    python = _python_blocks(make, frame, feature, inverted)
    _compare(native, python)
    plain = _native_blocks(make, frame, feature, {"fold_weights": {"dgz_alignment": "none"}})
    name = "fold normalisation"
    np.testing.assert_allclose(np.sign(native[name]["rhs"]), -np.sign(plain[name]["rhs"]), atol=0)
