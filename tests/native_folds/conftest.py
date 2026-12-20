"""Fixtures for the native fold and mesh tests."""

from __future__ import annotations

from collections.abc import Callable, Iterator

import pytest

from LoopStructural import GeologicalModel, LoopStructuralConfig
from tests.model_golden.cases import get_case


@pytest.fixture
def native_fold_on() -> Iterator[None]:
    """Turn the native model on. Skip if the native fold support is missing."""
    loop_model_core = pytest.importorskip("loop_model_core")
    if getattr(loop_model_core, "NATIVE_MODEL_VERSION", 0) < 3:
        pytest.skip("loop_model_core NATIVE_MODEL_VERSION < 3")
    old = LoopStructuralConfig.native_model
    LoopStructuralConfig.native_model = True
    yield
    LoopStructuralConfig.native_model = old


@pytest.fixture
def case_model() -> Callable[[str, bool], GeologicalModel]:
    """Return a factory that loads a golden case without building it."""

    def make(case_id: str, native: bool) -> GeologicalModel:
        model = GeologicalModel.load_recipe(get_case(case_id).recipe_path, solved_fields=False)
        model._native_model_enabled = native
        model._native_build_enabled = native
        return model

    return make
