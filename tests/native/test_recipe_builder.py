"""Test the recipe builder package of the engine (`loop_model_core`)."""

from __future__ import annotations

import pytest

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

OLD_NAMES = [
    "ENGINE_VERSION",
    "FAULT_KERNEL_VERSION",
    "RECIPE_VERSION",
    "BlockedError",
    "BuildError",
    "CallbackError",
    "CancelledError",
    "CoreError",
    "DataError",
    "EditError",
    "EngineError",
    "EnginePanicError",
    "FaultChain",
    "GridField",
    "InstructionsError",
    "InUseError",
    "Model",
    "NoCallbackError",
    "NoConvergenceError",
    "PendingEditsError",
    "RecipeError",
    "RecipeVersionError",
    "UnknownFeatureError",
    "UnsupportedEventsError",
    "_cli_main",
    "_engine_error_for_test",
    "_panic_for_test",
]


def test_package_exports() -> None:
    """Check that the package exports the old names and the builder classes."""
    for name in OLD_NAMES:
        assert hasattr(lm, name), name
    assert lm.Model is lm.loop_model_core.Model
    for name in ("RecipeBuilder", "FeatureHandle"):
        assert name in lm.__all__, name
        assert hasattr(lm, name), name
