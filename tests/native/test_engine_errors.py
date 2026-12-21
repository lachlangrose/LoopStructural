"""Test the error kinds, the refused Python functions and the edge cases of `loop_model_core.Model`."""

from __future__ import annotations

import shutil

import numpy as np
import pytest

from tests.native.engine_fixtures import CASES, cli_binary, v3_recipe  # noqa: F401

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

THROW = "an_fault_throw"

KINDS = {
    "recipe": lm.RecipeError,
    "recipe_version": lm.RecipeVersionError,
    "no_callback": lm.NoCallbackError,
    "callback": lm.CallbackError,
    "unknown_feature": lm.UnknownFeatureError,
    "data": lm.DataError,
    "edit": lm.EditError,
    "in_use": lm.InUseError,
    "instructions": lm.InstructionsError,
    "unsupported_events": lm.UnsupportedEventsError,
    "no_convergence": lm.NoConvergenceError,
    "pending_edits": lm.PendingEditsError,
    "blocked": lm.BlockedError,
    "core": lm.CoreError,
    "build": lm.BuildError,
    "cancelled": lm.CancelledError,
}


def _function(point):
    """Give a Python function for the tests of the refused functions."""
    return point


@pytest.fixture()
def model(v3_recipe) -> lm.Model:  # noqa: F811
    """Give a new model of `an_fault_throw` that no test shares."""
    return lm.Model.from_file(v3_recipe(THROW))


def test_sc003_each_kind_raises_its_subclass():
    assert len(KINDS) == 16
    for kind, error_class in KINDS.items():
        with pytest.raises(error_class) as raised:
            lm._engine_error_for_test(kind)
        assert type(raised.value) is error_class
        assert isinstance(raised.value, lm.EngineError)
    with pytest.raises(ValueError, match="unknown error kind"):
        lm._engine_error_for_test("no_such_kind")


def test_sc003_a_panic_gives_an_error_and_the_process_continues():
    with pytest.raises(lm.EnginePanicError, match="panic for test") as raised:
        lm._panic_for_test()
    assert isinstance(raised.value, lm.EngineError)
    # The process is still alive: a second call works in the same way.
    with pytest.raises(lm.EnginePanicError):
        lm._panic_for_test()


def test_sc003_a_version_2_recipe_names_the_conversion():
    with pytest.raises(lm.RecipeVersionError, match="loop-model convert"):
        lm.Model.from_file(CASES / THROW / "recipe.yaml")


def test_sc003_bad_yaml_text_gives_a_recipe_error():
    with pytest.raises(lm.RecipeError):
        lm.Model.from_text("model: [1")


def test_sc003_an_unknown_feature_is_named(model):
    with pytest.raises(lm.UnknownFeatureError, match="no_such"):
        model.evaluate("no_such", np.array([[100.0, 100.0, 100.0]]))


def test_sc003_a_bad_data_file_gives_a_data_error(v3_recipe, tmp_path):  # noqa: F811
    source = v3_recipe(THROW)
    shutil.copy(source, tmp_path / "recipe.yaml")
    (tmp_path / "data.csv").write_text(
        "X,Y,Z,val,feature_name,vx,vy,vz,vector_type\nabc,1,1,0,fault,,,,\n"
    )
    with pytest.raises(lm.DataError, match="data.csv"):
        lm.Model.from_file(tmp_path / "recipe.yaml")


def test_sc003_a_bad_edit_gives_an_edit_error(model):
    before = model.history
    with pytest.raises(lm.EditError, match="no_such"):
        model.edit("fault_displacement", fault="no_such", value=1.0)
    assert model.history == before


def test_sc003_removing_a_feature_in_use_gives_an_in_use_error(model):
    with pytest.raises(lm.InUseError, match="strati"):
        model.edit("remove_feature", name="fault")


def test_sc003_save_with_pending_edits_gives_an_error(model, tmp_path):
    model.update()
    model.edit("fault_displacement", fault="fault", value=50.0)
    with pytest.raises(lm.PendingEditsError):
        model.save(tmp_path / "saved.yaml")


def test_sc003_a_save_path_that_cannot_be_made_names_the_path(model, tmp_path):
    model.update()
    blocker = tmp_path / "a_file"
    blocker.write_text("not a folder")
    target = blocker / "saved.yaml"
    with pytest.raises(lm.EngineError) as raised:
        model.save(target)
    assert str(blocker) in str(raised.value)


def test_sc012_a_function_as_a_feature_entry_gives_a_type_error(model):
    with pytest.raises(TypeError, match="function"):
        model.edit("add_feature", entry=lambda p: p)
    with pytest.raises(TypeError, match="function"):
        model.edit("add_feature", entry={"kind": "foliation", "name": _function})


def test_sc012_a_function_as_a_profile_gives_a_type_error(model):
    with pytest.raises(TypeError, match="function"):
        model.edit("fault_profile", fault="fault", profile=_function)


def test_sc012_a_function_as_a_region_entry_gives_a_type_error(model):
    relationship = {
        "kind": "region",
        "target": "strati",
        "entry": {"feature": _function, "kind": "positive"},
    }
    with pytest.raises(TypeError, match="function"):
        model.edit("add_relationship", relationship=relationship)
    with pytest.raises(TypeError, match="function"):
        model.edit("add_relationship", relationship={**relationship, "entry": _function})


def test_sc012_a_function_in_a_from_dict_recipe_gives_a_type_error(model, v3_recipe):  # noqa: F811
    recipe = model.recipe
    recipe["model"]["features"][0]["profile"] = _function
    with pytest.raises(TypeError, match="function"):
        lm.Model.from_dict(recipe, base=v3_recipe(THROW).parent)


def test_fr009_a_refused_edit_changes_nothing(model):
    before = (model.recipe, model.stale, model.history)
    with pytest.raises(TypeError):
        model.edit("fault_profile", fault="fault", profile=_function)
    assert (model.recipe, model.stale, model.history) == before


def test_fr009_an_unknown_edit_kind_or_key_gives_a_value_error(model):
    with pytest.raises(ValueError, match="no_such_kind"):
        model.edit("no_such_kind")
    with pytest.raises(ValueError, match="bogus"):
        model.edit("fault_displacement", fault="fault", value=1.0, bogus=1)
    with pytest.raises(ValueError, match="fault_displacement"):
        model.edit("fault_displacement", fault="fault")


def test_fr009_a_nan_in_an_edit_argument_gives_a_value_error(model):
    before = model.history
    with pytest.raises(ValueError, match="NaN or infinite"):
        model.edit("fault_displacement", fault="fault", value=float("nan"))
    with pytest.raises(ValueError, match="NaN or infinite"):
        model.edit("fault_displacement", fault="fault", value=float("inf"))
    assert model.history == before
