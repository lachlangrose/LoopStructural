"""Test the 12 edit kinds of `loop_model_core.Model.edit` and the story of the edit and the update.

Most tests use `an_fault_throw` (one fault and one faulted foliation, `strati`) with a second
foliation `free` that no fault acts on. The history tests use `an_erosional_unconformity`.
"""

from __future__ import annotations

import numpy as np
import pytest

from tests.native.engine_fixtures import cli_binary, v3_recipe  # noqa: F401

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

THROW = "an_fault_throw"
UNCONFORMITY = "an_erosional_unconformity"

#: The data of the foliation `free`: 2 levels of 3 points that no fault moves.
FREE_ROWS = {
    "X": [100.0, 500.0, 900.0, 100.0, 500.0, 900.0],
    "Y": [500.0] * 6,
    "Z": [100.0] * 3 + [300.0] * 3,
    "val": [0.0] * 3 + [1.0] * 3,
    "feature_name": ["free"] * 6,
}

FREE_ENTRY = {
    "kind": "foliation",
    "name": "free",
    "faults": [],
    "cut_by": [],
    "regions": [],
    "settings": {"interpolatortype": "FDI", "nelements": 2000.0},
}

POINTS = np.array([[300.0, 500.0, 150.0], [700.0, 500.0, 150.0], [500.0, 300.0, 250.0]])


@pytest.fixture()
def model(v3_recipe) -> lm.Model:  # noqa: F811
    """Give a built model with a faulted foliation `strati` and an unfaulted foliation `free`."""
    built = lm.Model.from_file(v3_recipe(THROW))
    built.edit("add_feature", entry=FREE_ENTRY, data=FREE_ROWS)
    built.update()
    assert built.stale == []
    return built


@pytest.fixture()
def layers(v3_recipe) -> lm.Model:  # noqa: F811
    """Give a built model with 2 groups of units (`lower` and `upper`)."""
    built = lm.Model.from_file(v3_recipe(UNCONFORMITY))
    built.update()
    return built


def _check(model: lm.Model, impact: dict, expected: dict) -> None:
    """Check an impact dict, then check that the update builds the features of a new solve.

    Parameters
    ----------
    model : loop_model_core.Model
        The model, with the edit pending.
    impact : dict
        The result of `Model.edit`.
    expected : dict
        The expected impact: feature name to "new_solve" or "extent_only".
    """
    assert impact == expected
    assert list(impact) == list(expected)
    new_solve = [name for name, effect in expected.items() if effect == "new_solve"]
    assert sorted(model.stale) == sorted(new_solve)
    built = model.update()["built"]
    # The update builds each feature of a new solve, and no feature that the impact omits.
    assert sorted(built) == sorted(new_solve)
    assert set(built) <= set(expected)
    assert model.stale == []


def test_data_add_remove_and_set_name_the_owner_of_the_rows(model):
    row = {"X": [300.0], "Y": [500.0], "Z": [200.0], "val": [0.5], "feature_name": ["free"]}
    _check(model, model.edit("data", feature="free", add=row), {"free": "new_solve"})
    _check(model, model.edit("data", feature="free", remove=[0]), {"free": "new_solve"})
    set_cell = {"row": 0, "column": "val", "value": 0.1}
    _check(model, model.edit("data", feature="free", set=set_cell), {"free": "new_solve"})


def test_data_of_the_model_table_names_the_owner_of_the_changed_rows(model):
    row = {
        "X": [300.0],
        "Y": [300.0],
        "Z": [200.0],
        "val": [150.0],
        "feature_name": ["strati"],
        "vx": [np.nan],
        "vy": [np.nan],
        "vz": [np.nan],
        "vector_type": [None],
        "unit": [None],
        "kind": [None],
    }
    _check(model, model.edit("data", add=row), {"strati": "new_solve"})


def test_setting_names_the_feature_and_nothing_else(model):
    impact = model.edit("setting", feature="free", key="regularisation", value=2.0)
    _check(model, impact, {"free": "new_solve"})
    impact = model.edit("setting", feature="strati", key="regularisation", value=2.0)
    _check(model, impact, {"strati": "new_solve"})
    assert model.recipe["model"]["features"][1]["settings"]["regularisation"] == 2.0
    # A value of None removes the key.
    impact = model.edit("setting", feature="strati", key="regularisation", value=None)
    _check(model, impact, {"strati": "new_solve"})


def test_bounding_box_gives_all_features_a_new_solve(model):
    impact = model.edit(
        "bounding_box", origin=[0, 0, 0], maximum=[1000, 1000, 500], nsteps=[20, 20, 10]
    )
    _check(model, impact, {"fault": "new_solve", "strati": "new_solve", "free": "new_solve"})
    assert model.recipe["model"]["bounding_box"]["nsteps"] == [20, 20, 10]


def test_add_feature_needs_a_new_solve_of_the_new_feature_only(model):
    entry = {**FREE_ENTRY, "name": "second"}
    rows = {**FREE_ROWS, "feature_name": ["second"] * 6}
    _check(model, model.edit("add_feature", entry=entry, data=rows), {"second": "new_solve"})
    assert "second" in [f["name"] for f in model.recipe["model"]["features"]]


def test_remove_feature_names_nothing_and_builds_nothing(model):
    assert model.edit("remove_feature", name="free") == {}
    assert model.stale == []
    assert model.update()["built"] == []
    assert "free" not in [f["name"] for f in model.recipe["model"]["features"]]
    with pytest.raises(lm.UnknownFeatureError):
        model.evaluate("free", POINTS)


def test_add_and_remove_relationship_give_the_target_a_new_solve(model):
    fault_acts = {"kind": "fault_acts", "target": "free", "fault": "fault"}
    _check(
        model,
        model.edit("add_relationship", relationship=fault_acts),
        {"free": "new_solve"},
    )
    assert model.recipe["model"]["features"][2]["faults"] == ["fault"]
    _check(
        model,
        model.edit("remove_relationship", relationship=fault_acts),
        {"free": "new_solve"},
    )
    assert model.recipe["model"]["features"][2]["faults"] == []


def test_history_gives_the_lowest_group_a_new_solve(layers):
    unit = {"kind": "unit", "name": "lower_new", "id": 9, "thickness": 20.0}
    _check(
        layers,
        layers.edit("history", op="insert", index=2, event=unit),
        {"lower": "new_solve"},
    )
    names = [event["name"] for event in layers.history]
    assert names == ["lower_0", "lower_1", "lower_new", "upper_unconformity", "upper_1"]
    _check(
        layers,
        layers.edit("history", op="move", name="lower_new", index=0),
        {"lower": "new_solve"},
    )
    assert layers.history[0]["name"] == "lower_new"
    replacement = {"kind": "unit", "name": "lower_1", "id": 1, "thickness": 50.0}
    _check(
        layers,
        layers.edit("history", op="replace", name="lower_1", event=replacement),
        {"lower": "new_solve"},
    )
    _check(
        layers,
        layers.edit("history", op="remove", name="lower_new"),
        {"lower": "new_solve"},
    )
    assert "lower_new" not in [event["name"] for event in layers.history]


def test_history_rename_unit_changes_only_the_name(layers):
    assert layers.edit("history", op="rename_unit", name="lower_1", new_name="lower_x") == {}
    assert layers.stale == []
    assert layers.update()["built"] == []
    assert "lower_x" in [event["name"] for event in layers.history]
    assert "lower_1" not in [event["name"] for event in layers.history]


def test_history_insert_takes_the_feature_and_the_rows(v3_recipe):  # noqa: F811
    pd = pytest.importorskip("pandas")
    folder = v3_recipe(THROW).parent
    table = pd.read_csv(folder / "data.csv")
    rows = table[table["feature_name"] == "fault"][["X", "Y", "Z", "val", "feature_name"]].copy()
    rows["X"] = rows["X"] - 300.0
    rows["feature_name"] = "second_fault"
    built = lm.Model.from_file(v3_recipe(THROW))
    built.update()
    entry = {**built.recipe["model"]["features"][0], "name": "second_fault"}
    event = {"kind": "fault", "feature": "second_fault"}
    impact = built.edit("history", op="insert", index=1, event=event, feature=entry, data=rows)
    _check(built, impact, {"second_fault": "new_solve"})
    assert [item["feature"] for item in built.history] == ["fault", "second_fault"]


def test_fault_displacement_changes_the_extent_of_the_fault(model):
    impact = model.edit("fault_displacement", fault="fault", value=50.0)
    _check(model, impact, {"fault": "extent_only", "strati": "new_solve"})
    assert model.recipe["model"]["features"][0]["displacement"] == 50.0


def test_fault_profile_changes_the_extent_of_the_fault(model):
    impact = model.edit("fault_profile", fault="fault", profile=None)
    _check(model, impact, {"fault": "extent_only", "strati": "new_solve"})
    assert model.recipe["model"]["features"][0].get("profile") is None


def test_fault_steps_changes_the_extent_of_the_fault(model):
    impact = model.edit("fault_steps", fault="fault", steps=5)
    _check(model, impact, {"fault": "extent_only", "strati": "new_solve"})
    assert model.recipe["model"]["features"][0]["steps"] == 5


def test_geometry_updates_give_the_fault_a_new_solve(model):
    impact = model.edit("geometry_updates", fault="fault", updates=None)
    _check(model, impact, {"fault": "new_solve", "strati": "new_solve"})


def test_story_2_evaluate_with_pending_edits_gives_the_old_values(model):
    before = {name: model.evaluate(name, POINTS) for name in ("strati", "free")}
    model.edit("setting", feature="strati", key="regularisation", value=5.0)
    model.edit("data", feature="free", set={"row": 0, "column": "val", "value": 0.4})
    assert sorted(model.stale) == ["free", "strati"]
    for name, old in before.items():
        assert np.array_equal(model.evaluate(name, POINTS), old), name
    model.update()
    assert not np.array_equal(model.evaluate("free", POINTS), before["free"])


def test_story_2_save_with_fields_and_pending_edits_gives_an_error(model, tmp_path):
    model.edit("fault_displacement", fault="fault", value=50.0)
    target = tmp_path / "saved.yaml"
    with pytest.raises(lm.PendingEditsError):
        model.save(target, fields=True)
    assert not target.exists()
    model.update()
    model.save(target, fields=True)
    assert target.exists()


@pytest.mark.parametrize(
    "key, value, error",
    [
        ("nelements", -5.0, lm.InstructionsError),
        ("tol", -1.0, lm.NoConvergenceError),
    ],
)
def test_story_2_a_failing_update_undoes_the_edits_and_names_the_feature(model, key, value, error):
    recipe = model.recipe
    before = model.evaluate("free", POINTS)
    model.edit("setting", feature="free", key=key, value=value)
    assert model.stale == ["free"]
    with pytest.raises(error, match="free"):
        model.update()
    assert model.stale == []
    assert model.recipe == recipe
    assert np.array_equal(model.evaluate("free", POINTS), before)


def test_story_2_added_rows_as_a_dict_and_as_a_pandas_table_agree(v3_recipe):  # noqa: F811
    pd = pytest.importorskip("pandas")
    rows = {"X": [300.0], "Y": [500.0], "Z": [200.0], "val": [0.5], "feature_name": ["free"]}
    recipes = []
    for table in (rows, pd.DataFrame(rows)):
        built = lm.Model.from_file(v3_recipe(THROW))
        built.edit("add_feature", entry=FREE_ENTRY, data=FREE_ROWS)
        built.update()
        built.edit("data", feature="free", add=table)
        built.update()
        recipes.append(built.recipe)
    assert recipes[0] == recipes[1]
    assert len(recipes[0]["model"]["features"][2]["data_source"]["dataframe"]["data"]) == 7


def test_story_2_new_feature_rows_as_a_dict_and_as_a_pandas_table_give_the_same_recipe(
    v3_recipe,  # noqa: F811
):
    pd = pytest.importorskip("pandas")
    recipes = []
    for table in (FREE_ROWS, pd.DataFrame(FREE_ROWS)):
        built = lm.Model.from_file(v3_recipe(THROW))
        built.edit("add_feature", entry=FREE_ENTRY, data=table)
        recipes.append(built.recipe)
    assert recipes[0] == recipes[1]
