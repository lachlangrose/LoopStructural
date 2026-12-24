"""Test the recipe builder package of the engine (`loop_model_core`)."""

from __future__ import annotations

import copy
import math
import warnings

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


# The key lists below are copied from the serde names of `ScalarSettings` and
# `FaultSettings` in `packages/loop_model_core/src/recipe.rs`.
SCALAR_KEYS = {
    "buffer",
    "cgw",
    "cpw",
    "domain_buffer",
    "gpw",
    "interpolatortype",
    "ipw",
    "nelements",
    "npw",
    "position_tolerance",
    "regularisation",
    "solver",
    "solver_kwargs",
    "tol",
    "tpw",
}
FAULT_KEYS = {
    "buffer",
    "cpw",
    "fault_bounding_box_buffer",
    "fault_buffer",
    "fault_center",
    "fault_dip",
    "fault_dip_anisotropy",
    "fault_normal_vector",
    "fault_pitch",
    "fault_slip_vector",
    "fault_trace_anisotropy",
    "force_mesh_geometry",
    "gpw",
    "intermediate_axis",
    "interpolatortype",
    "ipw",
    "major_axis",
    "minor_axis",
    "nelements",
    "npw",
    "orthogonal_sample_rule",
    "points",
    "position_tolerance",
    "regularisation",
    "solver",
    "solver_kwargs",
    "step",
    "tol",
    "tpw",
    "w1",
    "w2",
    "w3",
}
SCHEMA = "LoopStructural.GeologicalModelRecipe"
ORIGIN = (0.0, 0.0, 0.0)
MAXIMUM = (1000.0, 1000.0, 500.0)
NAN = float("nan")


def _table() -> dict[str, list[object]]:
    """Make a small model table with a fresh copy of each list.

    Returns
    -------
    dict[str, list[object]]
        The columns X, Y, Z, feature_name, val, vx, vy, vz and vector_type. The feature
        ``strati`` has three value rows and one orientation row. The feature
        ``fault`` has two value rows and one orientation row.
    """
    nan = NAN
    rows = [
        (100.0, 100.0, 100.0, "strati", 0.0, nan, nan, nan, None),
        (500.0, 500.0, 100.0, "strati", 0.0, nan, nan, nan, None),
        (900.0, 900.0, 100.0, "strati", 0.0, nan, nan, nan, None),
        (500.0, 500.0, 150.0, "strati", nan, 0.0, 0.0, 1.0, "normal"),
        (500.0, 100.0, 200.0, "fault", 0.0, nan, nan, nan, None),
        (500.0, 900.0, 300.0, "fault", 0.0, nan, nan, nan, None),
        (500.0, 500.0, 250.0, "fault", nan, 1.0, 0.0, 0.0, "normal"),
    ]
    names = ["X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type"]
    return {name: [row[i] for row in rows] for i, name in enumerate(names)}


def _own(count: int = 2) -> dict[str, list[object]]:
    """Make a table of own rows (no ``feature_name`` column)."""
    return {
        "X": [float(100 * i) for i in range(count)],
        "Y": [10.0] * count,
        "Z": [20.0] * count,
        "val": [0.0] * count,
    }


def _builder(**kwargs: object) -> lm.RecipeBuilder:
    """Make a builder of the standard box."""
    return lm.RecipeBuilder(ORIGIN, MAXIMUM, **kwargs)


def _feature(recipe: dict, name: str) -> dict:
    """Return the feature entry of a recipe with a name."""
    found = [f for f in recipe["model"].get("features", []) if f["name"] == name]
    assert len(found) == 1, name
    return found[0]


def _rows(recipe: dict) -> list[dict]:
    """Return the rows of the inline table of a recipe as dictionaries."""
    frame = recipe["model"]["data_source"]["dataframe"]
    return [dict(zip(frame["columns"], row)) for row in frame["data"]]


def _events(recipe: dict) -> list[tuple[str, str]]:
    """Return (kind, name) of each history event."""
    return [(e["kind"], e.get("name") or e.get("feature")) for e in recipe["model"]["history"]]


def _is_empty(value: object) -> bool:
    """Check that a cell is empty (None or NaN)."""
    return value is None or (isinstance(value, float) and math.isnan(value))


# --- FR-001: box and table ----------------------------------------------------


def test_box_only_gives_a_recipe_with_no_data_and_no_feature() -> None:
    """Check the recipe of a builder with a box only."""
    recipe = _builder().to_dict()
    assert recipe["schema"] == SCHEMA
    assert recipe["version"] == 3
    model = recipe["model"]
    assert model["bounding_box"]["origin"] == [0.0, 0.0, 0.0]
    assert model["bounding_box"]["maximum"] == [1000.0, 1000.0, 500.0]
    assert model["history"] == []
    assert "data_source" not in model
    assert "features" not in model
    assert set(model["bounding_box"]) == {"origin", "maximum", "nsteps"}


def test_box_with_table_gives_an_inline_data_source() -> None:
    """Check that the model table goes into an inline data source."""
    recipe = _builder(data=_table()).to_dict()
    source = recipe["model"]["data_source"]
    assert source["kind"] == "inline"
    frame = source["dataframe"]
    assert {"X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type"} <= set(
        frame["columns"]
    )
    assert len(frame["data"]) == 7
    assert _rows(recipe)[0]["X"] == 100.0


def test_nsteps_default_follows_the_v1_rule() -> None:
    """Check the default nsteps of the box (0, 0, 0)-(1000, 1000, 500)."""
    recipe = _builder().to_dict()
    assert recipe["model"]["bounding_box"]["nsteps"] == [28, 28, 14]


def test_nsteps_argument_is_kept_and_local_keys_only_when_given() -> None:
    """Check nsteps, local_origin and local_rotation (FR-018)."""
    plain = _builder(nsteps=(10, 11, 12)).to_dict()["model"]["bounding_box"]
    assert plain["nsteps"] == [10, 11, 12]
    assert "local_origin" not in plain
    assert "local_rotation" not in plain
    rotation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    local = _builder(local_origin=(1.0, 2.0, 3.0), local_rotation=rotation)
    box = local.to_dict()["model"]["bounding_box"]
    assert box["local_origin"] == [1.0, 2.0, 3.0]
    assert box["local_rotation"] == rotation


@pytest.mark.parametrize("nsteps", [(1, 10, 10), (10, 10, 0)])
def test_nsteps_item_below_two_gives_value_error(nsteps: tuple) -> None:
    """Check that an nsteps item below 2 is refused."""
    with pytest.raises(ValueError, match="nsteps"):
        _builder(nsteps=nsteps)


@pytest.mark.parametrize("origin", [(0.0, 0.0), "abc", 5])
def test_box_origin_of_wrong_shape_is_refused(origin: object) -> None:
    """Check that an origin that is not 3 numbers is refused."""
    with pytest.raises((TypeError, ValueError), match="origin"):
        lm.RecipeBuilder(origin, MAXIMUM)


# --- FR-002, FR-003, FR-018: arguments and keys ------------------------------


def test_required_arguments_only_give_entries_with_no_settings_key() -> None:
    """Check that a call with the required arguments adds no settings key."""
    b = _builder()
    b.add_foliation("strati")
    b.add_fault("fault", 25.0)
    recipe = b.to_dict()
    strati = _feature(recipe, "strati")
    assert strati["kind"] == "foliation"
    assert "settings" not in strati
    fault = _feature(recipe, "fault")
    assert fault["kind"] == "fault"
    assert fault["displacement"] == 25.0
    assert "settings" not in fault
    assert "profile" not in fault
    assert "faults" not in fault


def test_foliation_named_arguments_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_foliation."""
    b = _builder()
    b.add_foliation("fault0", data=_own())
    b.add_foliation(
        "strati",
        data=_own(),
        interpolatortype="PLI",
        nelements=5000.0,
        tol=1e-3,
        faults=["fault0"],
        regularisation=2.0,
        cpw=0.5,
    )
    entry = _feature(b.to_dict(), "strati")
    assert entry["settings"] == {
        "interpolatortype": "PLI",
        "nelements": 5000.0,
        "tol": 1e-3,
        "regularisation": 2.0,
        "cpw": 0.5,
    }
    assert entry["faults"] == ["fault0"]


def test_fault_named_arguments_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_fault (table D6)."""
    b = _builder()
    other = b.add_fault("other", 1.0)
    b.add_fault("splay_parent", 1.0)
    b.add_fault(
        "fault",
        30.0,
        interpolatortype="FDI",
        nelements=2000.0,
        tol=1e-4,
        fault_slip_vector=[1.0, 0.0, 0.0],
        fault_normal_vector=[0.0, 1.0, 0.0],
        fault_center=[500.0, 500.0, 250.0],
        major_axis=800.0,
        minor_axis=400.0,
        intermediate_axis=300.0,
        faults=[other],
        force_mesh_geometry=True,
        points=False,
        fault_buffer=0.3,
        fault_trace_anisotropy=2.0,
        fault_dip=60.0,
        fault_dip_anisotropy=1.5,
        fault_pitch=90.0,
        splay="splay_parent",
        steps=4,
        regularisation=1.5,
    )
    entry = _feature(b.to_dict(), "fault")
    assert entry["displacement"] == 30.0
    assert entry["settings"] == {
        "interpolatortype": "FDI",
        "nelements": 2000.0,
        "tol": 1e-4,
        "fault_slip_vector": [1.0, 0.0, 0.0],
        "fault_normal_vector": [0.0, 1.0, 0.0],
        "fault_center": [500.0, 500.0, 250.0],
        "major_axis": 800.0,
        "minor_axis": 400.0,
        "intermediate_axis": 300.0,
        "force_mesh_geometry": True,
        "points": False,
        "fault_buffer": 0.3,
        "fault_trace_anisotropy": 2.0,
        "fault_dip": 60.0,
        "fault_dip_anisotropy": 1.5,
        "fault_pitch": 90.0,
        "regularisation": 1.5,
    }
    assert entry["faults"] == ["other"]
    assert entry["splays"] == ["splay_parent"]
    assert entry["steps"] == 4


@pytest.mark.parametrize(
    ("faultfunction", "profile"),
    [
        ("BaseFault", {"type": "BaseFault"}),
        ("BaseFault3D", {"type": "BaseFault3D"}),
        (
            {
                "type": "displacement",
                "gx": [0.0, 1.0],
                "gy": [0.0, 1.0],
                "gz": [0.0, 1.0],
                "scale": 2.0,
            },
            {
                "type": "displacement",
                "gx": [0.0, 1.0],
                "gy": [0.0, 1.0],
                "gz": [0.0, 1.0],
                "scale": 2.0,
            },
        ),
    ],
)
def test_faultfunction_goes_to_the_profile_key(faultfunction: object, profile: dict) -> None:
    """Check that faultfunction gives the profile key."""
    b = _builder()
    b.add_fault("fault", 10.0, faultfunction=faultfunction)
    assert _feature(b.to_dict(), "fault")["profile"] == profile


def test_unknown_settings_key_for_the_kind_gives_type_error() -> None:
    """Check that a key outside the settings set of the kind is refused."""
    with pytest.raises(TypeError, match="add_foliation.*fault_dip"):
        _builder().add_foliation("strati", fault_dip=3.0)


def test_interpolatortype_outside_the_eight_types_gives_value_error() -> None:
    """Check that a bad interpolator type is refused."""
    with pytest.raises(ValueError, match="interpolatortype"):
        _builder().add_foliation("strati", interpolatortype="XYZ")


def test_automatic_faults_are_the_later_faults_youngest_first() -> None:
    """Check the faults of a foliation that has no faults argument (OP2)."""
    b = _builder()
    b.add_foliation("early")
    b.add_fault("f1", 1.0)
    b.add_fault("f2", 1.0)
    b.add_foliation("late")
    recipe = b.to_dict()
    assert _feature(recipe, "early")["faults"] == ["f2", "f1"]
    assert "faults" not in _feature(recipe, "late")


# --- FR-020: handles ---------------------------------------------------------


def test_methods_return_handles_with_name_and_kind() -> None:
    """Check the handle of each method of story 1."""
    b = _builder()
    s = b.add_foliation("strati")
    f = b.add_fault("fault", 1.0)
    assert isinstance(s, lm.FeatureHandle)
    assert (s.name, s.kind) == ("strati", "foliation")
    assert (f.name, f.kind) == ("fault", "fault")
    assert str(s) == "strati"
    assert repr(s) == "FeatureHandle('strati', kind='foliation')"
    assert s == lm.FeatureHandle("strati", "foliation")
    assert s != f
    assert hash(s) == hash(lm.FeatureHandle("strati", "foliation"))


def test_name_and_handle_give_equal_recipes() -> None:
    """Check scenario 8: a name and a handle give the same recipe."""

    def make(use_handle: bool) -> dict:
        b = _builder(data=_table())
        f = b.add_fault("fault", 5.0)
        b.add_foliation("strati", faults=[f if use_handle else "fault"])
        return b.to_dict()

    assert make(True) == make(False)


def test_wrong_type_for_a_feature_reference_gives_type_error() -> None:
    """Check that a reference that is no str or handle is refused."""
    with pytest.raises(TypeError, match="faults"):
        _builder().add_foliation("strati", faults=[1])


# --- FR-004: history order ---------------------------------------------------


def test_history_follows_the_call_order_of_faults_and_foliations() -> None:
    """Check that faults add events and plain foliations add none."""
    b = _builder(data=_table())
    b.add_foliation("strati")
    b.add_fault("f1", 1.0)
    b.add_fault("f2", 1.0)
    assert _events(b.to_dict()) == [("fault", "f1"), ("fault", "f2")]


def test_units_history_order_and_unconformity_positions() -> None:
    """Check the order of a mixed call list and the erode and onlap events (D5)."""
    b = _builder()
    lower = b.add_foliation(
        "lower",
        units=[{"name": "L1", "thickness": 10.0}, {"name": "L2", "thickness": 10.0}],
    )
    b.add_fault("f", 20.0)
    upper = b.add_foliation("upper", units=[{"name": "U1", "thickness": 10.0}, "U2"])
    erode = b.add_unconformity(lower, 5.0)
    onlap = b.add_onlap_unconformity(upper, 15.0)
    assert erode.kind == "unconformity"
    assert onlap.kind == "unconformity"
    recipe = b.to_dict()
    assert _events(recipe) == [
        ("unconformity", "lower_unconformity"),
        ("unit", "L1"),
        ("unit", "L2"),
        ("fault", "f"),
        ("unit", "U1"),
        ("unit", "U2"),
        ("unconformity", "upper_onlap"),
    ]
    history = recipe["model"]["history"]
    assert history[0]["type"] == "erode"
    assert history[-1]["type"] == "onlap"
    assert history[1]["group"]["name"] == "lower"
    assert history[4]["group"]["name"] == "upper"
    assert "group" not in history[2]
    # The erode cuts L1 at the value 5: the group base is 5 and L1 is 5 thick.
    assert history[1]["group"]["base_value"] == 5.0
    assert history[1]["thickness"] == 5.0
    # The onlap at 15 cuts U2 at 5 above its base 10.
    assert history[5]["thickness"] == 5.0


def test_units_group_gives_no_feature_entry_and_keeps_settings_in_the_group() -> None:
    """Check that a foliation with units has its settings in the group block."""
    b = _builder()
    b.add_foliation("strati", units=["A", "B"], interpolatortype="PLI", base_value=2.0)
    recipe = b.to_dict()
    assert "features" not in recipe["model"]
    group = recipe["model"]["history"][0]["group"]
    assert group["name"] == "strati"
    assert group["base_value"] == 2.0
    assert group["settings"] == {"interpolatortype": "PLI"}


def test_units_unit_keys_go_into_the_unit_events() -> None:
    """Check name, id, colour and thickness of a unit event."""
    b = _builder()
    b.add_foliation(
        "strati",
        units=[{"name": "A", "thickness": 4.0, "id": 7, "colour": "#ff0000"}, "B"],
    )
    first, second = b.to_dict()["model"]["history"]
    assert first["name"] == "A"
    assert first["id"] == 7
    assert first["colour"] == "#ff0000"
    assert first["thickness"] == 4.0
    assert second == {"kind": "unit", "name": "B"}


def test_units_with_faults_argument_gives_value_error() -> None:
    """Check that faults and units together are refused."""
    with pytest.raises(ValueError, match="add_foliation.*faults"):
        _builder().add_foliation("strati", units=["A"], faults=["f"])


@pytest.mark.parametrize("units", [[5], [{"thickness": 1.0}], "A"])
def test_units_item_of_wrong_type_gives_type_error(units: object) -> None:
    """Check that a bad units argument is refused."""
    with pytest.raises(TypeError, match="units"):
        _builder().add_foliation("strati", units=units)


# --- OP3, D5: unconformities --------------------------------------------------


def test_unconformity_on_a_foliation_with_no_units_gives_value_error() -> None:
    """Check that an unconformity needs a group (OP3)."""
    b = _builder()
    b.add_foliation("strati")
    with pytest.raises(ValueError, match="strati"):
        b.add_unconformity("strati", 5.0)
    with pytest.raises(ValueError, match="strati"):
        b.add_onlap_unconformity("strati", 5.0)


def test_unconformity_on_a_missing_feature_gives_value_error() -> None:
    """Check that an unconformity on an unknown name is refused."""
    with pytest.raises(ValueError, match="ghost"):
        _builder().add_unconformity("ghost", 5.0)


def test_unconformity_second_of_the_same_kind_gives_value_error() -> None:
    """Check that a group has one unconformity of each kind."""
    b = _builder()
    b.add_foliation("strati", units=[{"name": "A", "thickness": 10.0}, "B"])
    b.add_unconformity("strati", 2.0)
    with pytest.raises(ValueError, match="strati"):
        b.add_unconformity("strati", 3.0)


def test_unconformity_base_value_that_differs_from_the_value_gives_value_error() -> None:
    """Check rule 2 of D5: base_value and value must agree."""
    b = _builder()
    b.add_foliation("strati", units=[{"name": "A", "thickness": 10.0}, "B"], base_value=1.0)
    with pytest.raises(ValueError, match="value"):
        b.add_unconformity("strati", 5.0)


def test_unconformity_erode_drops_units_below_the_value_with_a_warning() -> None:
    """Check the D5 drop of an erode unconformity: units, warning and thickness."""
    b = _builder()
    b.add_foliation(
        "strati",
        units=[{"name": "A", "thickness": 10.0}, {"name": "B", "thickness": 10.0}, "C"],
    )
    with pytest.warns(UserWarning, match="A"):
        b.add_unconformity("strati", 14.0)
    history = b.to_dict()["model"]["history"]
    assert [e.get("name") for e in history] == ["strati_unconformity", "B", "C"]
    assert history[1]["thickness"] == 6.0
    assert history[1]["group"]["base_value"] == 14.0


def test_unconformity_erode_with_no_unit_left_gives_value_error() -> None:
    """Check that an erode above all units is refused."""
    b = _builder()
    b.add_foliation("strati", units=[{"name": "A", "thickness": 10.0}])
    with pytest.raises(ValueError, match="30"), warnings.catch_warnings():
        warnings.simplefilter("ignore")
        b.add_unconformity("strati", 30.0)


def test_unconformity_onlap_drops_units_above_the_value_with_a_warning() -> None:
    """Check the D5 drop of an onlap unconformity: units, warning and thickness."""
    b = _builder()
    b.add_foliation(
        "strati",
        units=[{"name": "A", "thickness": 10.0}, {"name": "B", "thickness": 10.0}, "C"],
    )
    with pytest.warns(UserWarning, match="C"):
        b.add_onlap_unconformity("strati", 15.0)
    history = b.to_dict()["model"]["history"]
    assert [e.get("name") for e in history] == ["A", "B", "strati_onlap"]
    assert history[1]["thickness"] == 5.0


def test_unconformity_name_already_used_gives_value_error() -> None:
    """Check that a feature named like an unconformity event is refused."""
    b = _builder()
    b.add_foliation("strati", units=[{"name": "A", "thickness": 10.0}, "B"])
    b.add_unconformity("strati", 2.0)
    with pytest.raises(ValueError, match="strati_unconformity"):
        b.add_fault("strati_unconformity", 1.0)


# --- basement ----------------------------------------------------------------


def test_basement_none_adds_no_event_and_false_disables_it() -> None:
    """Check the basement rules (D3)."""
    assert _events(_builder().to_dict()) == []
    recipe = _builder(basement=False).to_dict()
    assert recipe["model"]["history"][0] == {"kind": "basement", "enabled": False}


def test_basement_mapping_gives_a_basement_event_and_other_keys_fail() -> None:
    """Check a basement mapping and a mapping with a wrong key."""
    recipe = _builder(basement={"name": "bedrock", "colour": "#808080"}).to_dict()
    event = recipe["model"]["history"][0]
    assert event["kind"] == "basement"
    assert event["name"] == "bedrock"
    assert event["colour"] == "#808080"
    with pytest.raises(TypeError, match="basement"):
        _builder(basement={"thickness": 3.0})


# --- frame model ---------------------------------------------------------------


def test_frame_model_is_written() -> None:
    """Check that the frame model goes to the model mapping."""
    recipe = _builder(frame_model="direction_distance").to_dict()
    assert recipe["model"]["frame_model"] == "direction_distance"


def test_frame_model_default_is_absent() -> None:
    """Check that no frame model key is written when the argument is not given."""
    assert "frame_model" not in _builder().to_dict()["model"]


def test_frame_model_rejects_other_text() -> None:
    """Check that a frame model other than the two names gives value error."""
    with pytest.raises(ValueError, match="RecipeBuilder: frame_model must be"):
        _builder(frame_model="radial")


# --- FR-005, FR-006: tables ---------------------------------------------------


def test_own_rows_replace_model_rows_with_a_warning() -> None:
    """Check that own rows replace the model rows of the same feature."""
    b = _builder(data=_table())
    with pytest.warns(UserWarning, match="strati") as record:
        b.add_foliation("strati", data=_own(2))
    text = str(record[0].message)
    assert "add_foliation" in text
    assert "4" in text
    rows = _rows(b.to_dict())
    strati = [r for r in rows if r["feature_name"] == "strati"]
    assert len(strati) == 2
    assert [r["X"] for r in strati] == [0.0, 100.0]
    assert len([r for r in rows if r["feature_name"] == "fault"]) == 3


def test_own_rows_with_no_clash_give_no_warning_and_are_added() -> None:
    """Check that own rows of a new feature are added to the model rows."""
    b = _builder(data=_table())
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        b.add_foliation("other", data=_own(3))
    rows = _rows(b.to_dict())
    assert len(rows) == 10
    assert len([r for r in rows if r["feature_name"] == "other"]) == 3


def test_table_without_the_needed_columns_gives_value_error() -> None:
    """Check that a table without X, Y, Z or feature_name is refused."""
    with pytest.raises(ValueError, match="feature_name"):
        _builder(data={"X": [1.0], "Y": [1.0], "Z": [1.0]})
    with pytest.raises(ValueError, match="Z"):
        _builder().add_foliation("strati", data={"X": [1.0], "Y": [1.0], "val": [0.0]})


def test_table_values_pass_with_no_rounding() -> None:
    """Check that a float goes through to the recipe with no change."""
    table = {"X": [0.1 + 0.2], "Y": [1e-17], "Z": [123456789.123456789], "val": [0.0]}
    b = _builder()
    b.add_foliation("strati", data=table)
    row = _rows(b.to_dict())[0]
    assert row["X"] == 0.1 + 0.2
    assert row["Y"] == 1e-17
    assert row["Z"] == 123456789.123456789


def test_table_is_copied_at_the_call() -> None:
    """Check that a change of the table after the call has no effect (FR-012)."""
    table = _table()
    b = _builder(data=table)
    first = b.to_dict()
    table["X"][0] = -5.0
    table["X"].append(1.0)
    assert b.to_dict() == first


# --- FR-007: refusals ---------------------------------------------------------


@pytest.mark.parametrize("method", ["add_foliation", "add_fault"])
@pytest.mark.parametrize("argument", ["index", "damp"])
def test_unsupported_argument_for_all_methods_gives_value_error(method: str, argument: str) -> None:
    """Check the rows `index` and `damp` of the unsupported table."""
    b = _builder()
    args = ("strati",) if method == "add_foliation" else ("fault", 1.0)
    with pytest.raises(ValueError, match=f"{method}: the argument '{argument}' is not supported"):
        getattr(b, method)(*args, **{argument: 1})


@pytest.mark.parametrize(
    "argument",
    [
        "splayregion",
        "data_region",
        "fault_extent",
        "fault_influence",
        "fault_vectical_radius",
    ],
)
def test_unsupported_argument_of_add_fault_gives_value_error(argument: str) -> None:
    """Check the fault rows of the unsupported table."""
    with pytest.raises(
        ValueError, match=f"add_fault: the argument '{argument}' is not supported by the engine"
    ):
        _builder().add_fault("fault", 1.0, **{argument: 1.0})


def test_faultfunction_object_gives_type_error() -> None:
    """Check that a faultfunction that is no str or mapping is refused."""
    with pytest.raises(TypeError, match="faultfunction"):
        _builder().add_fault("fault", 1.0, faultfunction=object())


def test_unknown_keyword_gives_type_error_with_a_suggestion() -> None:
    """Check the text of an unknown keyword that is close to a key."""
    with pytest.raises(TypeError, match="did you mean 'interpolatortype'"):
        _builder().add_foliation("strati", interpolator_type="PLI")
    with pytest.raises(TypeError, match="add_fault: unknown argument 'zzzqqq'"):
        _builder().add_fault("fault", 1.0, zzzqqq=1)


def test_duplicate_name_gives_value_error_that_names_both() -> None:
    """Check that the second use of a name names both features."""
    b = _builder()
    b.add_foliation("same")
    with pytest.raises(
        ValueError, match="add_fault: the name 'same' is already used by the foliation 'same'"
    ):
        b.add_fault("same", 1.0)
    with pytest.raises(ValueError, match="already used by the foliation"):
        b.add_foliation("same")


@pytest.mark.parametrize(
    ("kwargs", "argument"),
    [
        ({"displacement": "x"}, "displacement"),
        ({"displacement": 1.0, "fault_slip_vector": [1.0, 2.0]}, "fault_slip_vector"),
        ({"displacement": 1.0, "fault_center": "abc"}, "fault_center"),
        ({"displacement": 1.0, "nelements": "many"}, "nelements"),
        ({"displacement": 1.0, "faults": "fault0"}, "faults"),
    ],
)
def test_wrong_types_give_type_error_that_names_the_argument(kwargs: dict, argument: str) -> None:
    """Check that a wrong argument type is refused with the argument name."""
    with pytest.raises(TypeError, match=argument):
        _builder().add_fault("fault", **kwargs)


def test_name_that_is_not_a_string_gives_type_error() -> None:
    """Check that a name must be a str."""
    with pytest.raises(TypeError, match="name"):
        _builder().add_foliation(5)


# --- FR-008, FR-010: loader --------------------------------------------------


def test_mapping_loads_in_the_engine_with_no_solve() -> None:
    """Check that Model.from_dict loads the mapping of a builder of all methods."""
    b = _builder(data=_table())
    fault = b.add_fault("fault", 25.0, fault_slip_vector=[0.0, 0.0, 1.0])
    b.add_foliation("strati", interpolatortype="FDI", nelements=5000.0, faults=[fault])
    recipe = b.to_dict()
    model = lm.Model.from_dict(recipe)
    assert isinstance(model, lm.Model)
    b.check()


def test_units_mapping_loads_in_the_engine_with_unconformities() -> None:
    """Check that a builder with units and both unconformities loads."""
    table = _table()
    cols = ("X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type")
    rows = [
        (200.0, 200.0, 50.0, "lower", 7.0, NAN, NAN, NAN, None),
        (400.0, 400.0, 60.0, "lower", NAN, 0.0, 0.0, 1.0, "normal"),
        (200.0, 500.0, 300.0, "upper", 3.0, NAN, NAN, NAN, None),
        (300.0, 500.0, 320.0, "upper", NAN, 0.0, 0.0, 1.0, "normal"),
    ]
    for i, name in enumerate(cols):
        table[name].extend(row[i] for row in rows)
    b = _builder(data=table)
    lower = b.add_foliation(
        "lower", units=[{"name": "L1", "thickness": 10.0}, {"name": "L2", "thickness": 10.0}]
    )
    b.add_foliation("upper", units=[{"name": "U1", "thickness": 10.0}, "U2"])
    assert lower.name == "lower"
    # Two adjacent groups need a contact between them (the engine joins units
    # with no contact into one group), so the erode is on the upper group.
    b.add_unconformity("upper", 5.0)
    b.add_onlap_unconformity("upper", 15.0)
    b.check()
    lm.Model.from_dict(b.to_dict())


def test_build_with_a_feature_with_no_rows_names_the_feature() -> None:
    """Check that the engine error of a feature with no rows names it.

    The loader accepts a feature with no rows, so ``check`` passes. The
    instructions of ``update`` refuse it, so ``build`` gives the error.
    """
    b = _builder(data={"X": [1.0], "Y": [1.0], "Z": [1.0], "feature_name": ["other"], "val": [0.0]})
    b.add_foliation("strati")
    assert b.check() is None
    with pytest.raises(lm.InstructionsError, match="strati"):
        b.build()


def test_check_with_a_missing_feature_names_both() -> None:
    """Check that the loader error of a missing feature names both features."""
    b = _builder(data=_table())
    b.add_fault("fault", 5.0, faults=["ghost"])
    with pytest.raises(lm.EngineError, match="ghost"):
        b.check()


def test_build_with_no_feature_gives_value_error() -> None:
    """Check that build of an empty builder is refused."""
    with pytest.raises(ValueError, match="no feature"):
        _builder().build()


def _settings_recipe(kind: str, settings: dict) -> dict:
    """Make a version 3 recipe with one feature that has settings."""
    columns = ["X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type"]
    table = _table()
    data = [
        [table[c][i] if table[c][i] == table[c][i] else None for c in columns] for i in range(7)
    ]
    feature: dict = {
        "kind": kind,
        "name": "fault" if kind == "fault" else "strati",
        "settings": settings,
    }
    if kind == "fault":
        feature["displacement"] = 10.0
    return {
        "schema": SCHEMA,
        "version": 3,
        "model": {
            "bounding_box": {
                "origin": [0, 0, 0],
                "maximum": [1000, 1000, 500],
                "nsteps": [28, 28, 14],
            },
            "data_source": {"kind": "inline", "dataframe": {"columns": columns, "data": data}},
            "history": [{"kind": "fault", "feature": "fault"}] if kind == "fault" else [],
            "features": [feature],
        },
    }


_VALUES = {
    "interpolatortype": "FDI",
    "solver": "cg",
    "solver_kwargs": {"atol": 1e-8, "maxiter": 100, "rtol": 1e-6},
    "start_surface": {"point": [0.0, 0.0, 0.0], "normal": [0.0, 1.0, 0.0]},
    "fault_center": [500.0, 500.0, 250.0],
    "fault_normal_vector": [1.0, 0.0, 0.0],
    "fault_slip_vector": [0.0, 0.0, 1.0],
    "force_mesh_geometry": True,
    "points": False,
    "orthogonal_sample_rule": "centroid",
    "step": 2,
    "regularisation": 1.0,
}


def test_settings_key_sets_equal_the_serde_names_of_recipe_rs() -> None:
    """Check the key sets of the builder module against recipe.rs."""
    from loop_model_core.builder import _FAULT_SETTINGS, _FOLIATION_SETTINGS

    assert set(_FOLIATION_SETTINGS) == SCALAR_KEYS
    assert set(_FAULT_SETTINGS) == FAULT_KEYS


@pytest.mark.parametrize(("kind", "keys"), [("foliation", SCALAR_KEYS), ("fault", FAULT_KEYS)])
def test_recipe_with_each_settings_key_loads(kind: str, keys: set) -> None:
    """Check that the engine loads a recipe with each settings key of a kind."""
    settings = {key: _VALUES.get(key, 0.5) for key in sorted(keys)}
    model = lm.Model.from_dict(_settings_recipe(kind, settings))
    assert isinstance(model, lm.Model)
    # The builder takes each key as a `**settings` argument and writes it as given.
    b = _builder(data=_table())
    if kind == "fault":
        b.add_fault("fault", 10.0, **settings)
    else:
        b.add_foliation("strati", **settings)
    entry = _feature(b.to_dict(), "fault" if kind == "fault" else "strati")
    assert entry["settings"] == settings
    b.check()


# --- FR-011, FR-012: save and copies -----------------------------------------


@pytest.mark.parametrize("suffix", [".yaml", ".json"])
def test_save_writes_a_file_that_the_engine_loads(tmp_path, suffix: str) -> None:
    """Check that save writes a file that Model.from_file loads."""
    b = _builder(data=_table())
    b.add_fault("fault", 25.0)
    b.add_foliation("strati")
    path = tmp_path / f"model{suffix}"
    b.save(path)
    assert path.exists()
    loaded = lm.Model.from_file(path)
    assert loaded.recipe == lm.Model.from_dict(b.to_dict()).recipe


def test_change_after_to_dict_does_not_change_the_first_mapping() -> None:
    """Check that to_dict gives a copy and that later calls leave it alone."""
    b = _builder(data=_table())
    b.add_foliation("strati")
    first = b.to_dict()
    snapshot = copy.deepcopy(first)
    b.add_fault("fault", 1.0)
    assert first == snapshot
    assert b.to_dict() != first
    first["model"]["history"].append({"kind": "junk"})
    first["model"]["data_source"]["dataframe"]["data"].clear()
    assert b.to_dict() != first
    assert len(_rows(b.to_dict())) == 7


# --- D5, rule R8: rows of a group ---------------------------------------------


def _group_builder(rows: list[tuple]) -> lm.RecipeBuilder:
    """Make a builder with the group ``strati`` (A 0-10, B 10-20, C above)."""
    names = ["X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type"]
    table = {name: [row[i] for row in rows] for i, name in enumerate(names)}
    b = _builder(data=table)
    b.add_foliation(
        "strati",
        units=[{"name": "A", "thickness": 10.0}, {"name": "B", "thickness": 10.0}, "C"],
    )
    return b


def test_units_group_rows_follow_rule_r8() -> None:
    """Check val rows, vector rows, rows with both, and the other-feature rows."""
    rows = [
        (1.0, 1.0, 1.0, "strati", 5.0, NAN, NAN, NAN, None),
        (2.0, 2.0, 2.0, "strati", 15.0, NAN, NAN, NAN, None),
        (3.0, 3.0, 3.0, "strati", NAN, 0.0, 0.0, 1.0, "normal"),
        (4.0, 4.0, 4.0, "strati", 25.0, 0.0, 1.0, 0.0, "normal"),
        (5.0, 5.0, 5.0, "other", 0.0, NAN, NAN, NAN, None),
    ]
    got = _rows(_group_builder(rows).to_dict())
    group = [r for r in got if _is_empty(r["feature_name"]) and not _is_empty(r.get("unit"))]
    pairs = sorted((r["X"], r["kind"], r["unit"]) for r in group)
    assert pairs == [
        (1.0, "value", "A"),
        (2.0, "value", "B"),
        (3.0, "orientation", "A"),
        (4.0, "orientation", "A"),
        (4.0, "value", "C"),
    ]
    other = [r for r in got if r["feature_name"] == "other"]
    assert len(other) == 1
    assert _is_empty(other[0].get("unit"))


def test_units_group_row_with_neither_value_nor_vector_is_dropped_with_a_warning() -> None:
    """Check that a row with no val and no vector is dropped and named."""
    rows = [
        (1.0, 1.0, 1.0, "strati", 5.0, NAN, NAN, NAN, None),
        (2.0, 2.0, 2.0, "strati", NAN, NAN, NAN, NAN, None),
        (3.0, 3.0, 3.0, "strati", NAN, NAN, NAN, NAN, None),
    ]
    b = _group_builder(rows)
    with pytest.warns(UserWarning, match="strati") as record:
        got = _rows(b.to_dict())
    assert any("2" in str(w.message) for w in record)
    assert len(got) == 1


def test_units_group_row_with_a_tangent_value_gives_value_error() -> None:
    """Check that a tangent value in a group row is refused."""
    rows = [(1.0, 1.0, 1.0, "strati", 5.0, NAN, NAN, NAN, None)]
    names = ["X", "Y", "Z", "feature_name", "val", "vx", "vy", "vz", "vector_type"]
    table = {name: [row[i] for row in rows] for i, name in enumerate(names)}
    table["tangent"] = [1.0]
    with pytest.raises(ValueError, match="tangent"):
        b = _builder(data=table)
        b.add_foliation("strati", units=["A", "B"])
        b.to_dict()


# --- Story 2: folds, domain faults, abutting faults and splays ---------------
# The key lists below are copied from the serde names of `FrameSettings`,
# `FoldedFoliationSettings` and `FoldedFoldFrameSettings` in
# `packages/loop_model_core/src/recipe.rs`.
FRAME_KEYS = {
    "buffer",
    "cpw",
    "domain_buffer",
    "gpw",
    "interpolatortype",
    "ipw",
    "nelements",
    "npw",
    "orthogonal_sample_rule",
    "position_tolerance",
    "regularisation",
    "solver",
    "solver_kwargs",
    "start_surface",
    "step",
    "tol",
    "tpw",
    "w1",
    "w2",
    "w3",
}
FOLDED_FOLIATION_KEYS = {
    "av_fold_axis",
    "axis_calculate_wavelength",
    "axis_profile",
    "axis_profile_type",
    "axis_wl",
    "buffer",
    "cgw",
    "cpw",
    "domain_buffer",
    "fold_axis",
    "fold_axis_w",
    "fold_norm",
    "fold_normalisation",
    "fold_orientation",
    "fold_regularisation",
    "fold_weights",
    "gpw",
    "interpolatortype",
    "invert_fold_norm",
    "ipw",
    "limb_calculate_wavelength",
    "limb_profile",
    "limb_profile_type",
    "limb_wl",
    "nelements",
    "npw",
    "position_tolerance",
    "regularisation",
    "solver",
    "solver_kwargs",
    "svario",
    "tol",
    "tpw",
}
FOLDED_FRAME_KEYS = {
    "av_fold_axis",
    "axis_calculate_wavelength",
    "axis_profile",
    "axis_profile_type",
    "axis_wl",
    "buffer",
    "cpw",
    "domain_buffer",
    "fold_axis",
    "fold_axis_w",
    "fold_norm",
    "fold_normalisation",
    "fold_orientation",
    "fold_regularisation",
    "fold_weights",
    "gpw",
    "interpolatortype",
    "ipw",
    "limb_calculate_wavelength",
    "limb_profile",
    "limb_profile_type",
    "limb_wl",
    "nelements",
    "npw",
    "orthogonal_sample_rule",
    "position_tolerance",
    "regularisation",
    "solver",
    "solver_kwargs",
    "start_surface",
    "step",
    "svario",
    "tol",
    "tpw",
    "w1",
    "w2",
    "w3",
}
_FOLD_VALUES = {
    **_VALUES,
    "interpolatortype": "DFI",
    "axis_profile": {"type": "FOURIER_SERIES", "c0": 0.0, "c1": 1.0, "c2": 0.0, "w": 1.0},
    "limb_profile": {
        "type": "TRIGONOMETRIC",
        "origin": 0.0,
        "wavelength": 100.0,
        "inflectionpointangle_min": -1.0,
        "inflectionpointangle_max": 1.0,
    },
    "axis_profile_type": "FOURIER_SERIES",
    "limb_profile_type": "TRIGONOMETRIC",
    "fold_axis": [0.0, 1.0, 0.0],
    "fold_regularisation": [0.1, 0.1, 0.1],
    "fold_weights": {"dgz_alignment": "warn", "fold_axis_w": 0.1, "sample_rule": "centroid"},
    "av_fold_axis": True,
    "axis_calculate_wavelength": True,
    "limb_calculate_wavelength": True,
    "svario": True,
    "invert_fold_norm": False,
}
_FOLD_KIND_KEYS = {
    "fold_frame": FRAME_KEYS,
    "folded_foliation": FOLDED_FOLIATION_KEYS,
    "folded_fold_frame": FOLDED_FRAME_KEYS,
}


def _table_with(*names: str) -> dict[str, list[object]]:
    """Make the standard model table and add a value row and a vector row of each name."""
    table = _table()
    for name in names:
        row = (400.0, 400.0, 100.0, name, 1.0, NAN, NAN, NAN, None)
        vector = (450.0, 450.0, 120.0, name, NAN, 0.0, 0.0, 1.0, "normal")
        for i, column in enumerate(table):
            table[column].extend([row[i], vector[i]])
    return table


def _to_json_rows(table: dict[str, list[object]]) -> list[list[object]]:
    """Make the rows of an inline table from the columns, with ``None`` for NaN."""
    columns = list(table)
    count = len(table[columns[0]])
    return [
        [None if table[c][i] != table[c][i] else table[c][i] for c in columns] for i in range(count)
    ]


def _fold_frame_recipe(kind: str, settings: dict) -> dict:
    """Make a version 3 recipe with a fold frame and one feature that has settings.

    Parameters
    ----------
    kind : str
        ``fold_frame``, ``folded_foliation`` or ``folded_fold_frame``.
    settings : dict
        The settings of the feature.
    """
    table = _table_with("frame", "target")
    feature: dict = {"kind": kind, "name": "target", "settings": settings}
    features: list[dict] = [{"kind": "fold_frame", "name": "frame"}]
    if kind == "fold_frame":
        feature = {"kind": kind, "name": "target", "settings": settings}
    else:
        feature["fold_frame"] = "frame"
    features.append(feature)
    return {
        "schema": SCHEMA,
        "version": 3,
        "model": {
            "bounding_box": {
                "origin": [0, 0, 0],
                "maximum": [1000, 1000, 500],
                "nsteps": [28, 28, 14],
            },
            "data_source": {
                "kind": "inline",
                "dataframe": {"columns": list(table), "data": _to_json_rows(table)},
            },
            "history": [],
            "features": features,
        },
    }


# --- fold frames and folded features ------------------------------------------


def test_fold_frame_gives_a_handle_a_feature_and_no_history_event() -> None:
    """Check the handle, the entry and the history of add_fold_frame."""
    b = _builder()
    handle = b.add_fold_frame("frame")
    assert isinstance(handle, lm.FeatureHandle)
    assert (handle.name, handle.kind) == ("frame", "fold_frame")
    recipe = b.to_dict()
    assert _feature(recipe, "frame") == {"kind": "fold_frame", "name": "frame"}
    assert recipe["model"]["history"] == []


def test_fold_frame_named_arguments_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_fold_frame."""
    b = _builder()
    b.add_fault("fault", 1.0)
    b.add_fold_frame(
        "frame",
        data=_own(),
        interpolatortype="PLI",
        nelements=2000.0,
        tol=1e-3,
        buffer=0.2,
        faults=["fault"],
        regularisation=2.0,
    )
    entry = _feature(b.to_dict(), "frame")
    assert entry["settings"] == {
        "interpolatortype": "PLI",
        "nelements": 2000.0,
        "tol": 1e-3,
        "buffer": 0.2,
        "regularisation": 2.0,
    }
    assert entry["faults"] == ["fault"]


def test_fold_frame_with_a_key_of_another_kind_gives_type_error() -> None:
    """Check that a fault key is not a key of a fold frame."""
    with pytest.raises(TypeError, match="add_fold_frame: unknown argument 'major_axis'"):
        _builder().add_fold_frame("frame", major_axis=2.0)


def test_folded_foliation_takes_the_last_fold_frame_when_none_is_given() -> None:
    """Check the default of the fold_frame argument of add_folded_foliation."""
    b = _builder()
    b.add_fold_frame("first")
    b.add_fold_frame("second")
    handle = b.add_folded_foliation("limb")
    assert (handle.name, handle.kind) == ("limb", "folded_foliation")
    entry = _feature(b.to_dict(), "limb")
    assert entry["kind"] == "folded_foliation"
    assert entry["fold_frame"] == "second"
    assert "settings" not in entry


def test_folded_foliation_takes_the_last_folded_fold_frame_when_none_is_given() -> None:
    """Check that a folded fold frame counts as the last fold frame."""
    b = _builder()
    b.add_fold_frame("frame")
    b.add_folded_fold_frame("inner")
    b.add_folded_foliation("limb")
    assert _feature(b.to_dict(), "limb")["fold_frame"] == "inner"


def test_folded_foliation_with_a_fold_frame_argument_ignores_the_last_frame() -> None:
    """Check that a given fold frame wins over the last one."""
    b = _builder()
    first = b.add_fold_frame("first")
    b.add_fold_frame("second")
    b.add_folded_foliation("limb", fold_frame=first)
    assert _feature(b.to_dict(), "limb")["fold_frame"] == "first"


def test_folded_foliation_with_no_fold_frame_gives_value_error() -> None:
    """Check that no fold frame and no argument is refused."""
    with pytest.raises(ValueError, match="add_folded_foliation.*fold_frame"):
        _builder().add_folded_foliation("limb")
    b = _builder()
    b.add_foliation("strati")
    b.add_fault("fault", 1.0)
    with pytest.raises(ValueError, match="add_folded_foliation.*fold_frame"):
        b.add_folded_foliation("limb")


def test_folded_foliation_named_arguments_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_folded_foliation."""
    b = _builder()
    b.add_fold_frame("frame")
    b.add_fault("fault", 1.0)
    b.add_folded_foliation(
        "limb",
        data=_own(),
        interpolatortype="DFI",
        nelements=3000.0,
        buffer=0.3,
        svario=False,
        tol=1e-4,
        invert_fold_norm=True,
        faults=["fault"],
        fold_axis=[0.0, 1.0, 0.0],
        limb_wl=250.0,
    )
    entry = _feature(b.to_dict(), "limb")
    assert entry["settings"] == {
        "interpolatortype": "DFI",
        "nelements": 3000.0,
        "buffer": 0.3,
        "svario": False,
        "tol": 1e-4,
        "invert_fold_norm": True,
        "fold_axis": [0.0, 1.0, 0.0],
        "limb_wl": 250.0,
    }
    assert entry["faults"] == ["fault"]
    assert entry["fold_frame"] == "frame"


def test_folded_foliation_with_units_gives_a_feature_and_a_group_with_the_feature_key() -> None:
    """Check that the group block names the feature and holds no settings."""
    b = _builder()
    b.add_fold_frame("frame")
    handle = b.add_folded_foliation(
        "limb", units=[{"name": "F1", "thickness": 10.0}, "F2"], base_value=2.0, svario=True
    )
    assert handle.kind == "folded_foliation"
    recipe = b.to_dict()
    entry = _feature(recipe, "limb")
    assert entry["kind"] == "folded_foliation"
    assert entry["fold_frame"] == "frame"
    assert entry["settings"] == {"svario": True}
    history = recipe["model"]["history"]
    assert [(e["kind"], e["name"]) for e in history] == [("unit", "F1"), ("unit", "F2")]
    group = history[0]["group"]
    assert group["feature"] == "limb"
    assert group["base_value"] == 2.0
    assert "settings" not in group
    assert "group" not in history[1]


def test_folded_foliation_with_units_and_faults_gives_value_error() -> None:
    """Check that the history gives the faults of a folded group."""
    b = _builder()
    b.add_fold_frame("frame")
    with pytest.raises(ValueError, match="add_folded_foliation: the argument 'faults'"):
        b.add_folded_foliation("limb", units=["F1"], faults=["fault"])


def test_folded_fold_frame_gives_a_feature_with_the_fold_frame_and_no_event() -> None:
    """Check the handle, the entry and the history of add_folded_fold_frame."""
    b = _builder()
    b.add_fold_frame("frame")
    handle = b.add_folded_fold_frame("inner")
    assert (handle.name, handle.kind) == ("inner", "folded_fold_frame")
    recipe = b.to_dict()
    assert _feature(recipe, "inner") == {
        "kind": "folded_fold_frame",
        "name": "inner",
        "fold_frame": "frame",
    }
    assert recipe["model"]["history"] == []


def test_folded_fold_frame_named_arguments_and_given_frame_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_folded_fold_frame."""
    b = _builder()
    frame = b.add_fold_frame("frame")
    b.add_fold_frame("other")
    b.add_fault("fault", 1.0)
    b.add_folded_fold_frame(
        "inner",
        fold_frame=frame,
        data=_own(),
        interpolatortype="DFI",
        nelements=1500.0,
        tol=1e-2,
        faults=["fault"],
        fold_axis=[1.0, 0.0, 0.0],
    )
    entry = _feature(b.to_dict(), "inner")
    assert entry["fold_frame"] == "frame"
    assert entry["faults"] == ["fault"]
    assert entry["settings"] == {
        "interpolatortype": "DFI",
        "nelements": 1500.0,
        "tol": 1e-2,
        "fold_axis": [1.0, 0.0, 0.0],
    }


def test_folded_fold_frame_with_no_fold_frame_gives_value_error() -> None:
    """Check that no fold frame and no argument is refused."""
    with pytest.raises(ValueError, match="add_folded_fold_frame.*fold_frame"):
        _builder().add_folded_fold_frame("inner")


def test_fold_frame_names_and_handles_give_equal_recipes() -> None:
    """Check scenario 8 for the fold methods: a name and a handle give the same recipe."""

    def make(use_handle: bool) -> dict:
        b = _builder(data=_table())
        fault = b.add_fault("fault", 5.0)
        frame = b.add_fold_frame("frame", faults=[fault if use_handle else "fault"])
        inner = b.add_folded_fold_frame("inner", fold_frame=frame if use_handle else "frame")
        b.add_folded_foliation(
            "limb",
            fold_frame=inner if use_handle else "inner",
            faults=[fault if use_handle else "fault"],
        )
        return b.to_dict()

    assert make(True) == make(False)


def test_fold_reference_of_wrong_type_gives_type_error() -> None:
    """Check that a fold_frame that is no str or handle is refused."""
    with pytest.raises(TypeError, match="fold_frame"):
        _builder().add_folded_foliation("limb", fold_frame=1)
    with pytest.raises(TypeError, match="fold_frame"):
        _builder().add_folded_fold_frame("inner", fold_frame=1)


def test_fold_methods_with_a_duplicate_name_give_value_error_that_names_both() -> None:
    """Check the duplicate name rule for the fold methods."""
    b = _builder()
    b.add_foliation("same")
    with pytest.raises(ValueError, match="add_fold_frame: the name 'same' is already used"):
        b.add_fold_frame("same")
    b.add_fold_frame("frame")
    with pytest.raises(ValueError, match="add_folded_foliation: the name 'frame' is already used"):
        b.add_folded_foliation("frame")


@pytest.mark.parametrize("argument", ["index", "damp"])
def test_fold_methods_refuse_the_unsupported_arguments(argument: str) -> None:
    """Check the rows `index` and `damp` of the unsupported table for the fold methods."""
    for method, args in [
        ("add_fold_frame", ("frame",)),
        ("add_folded_foliation", ("limb",)),
        ("add_folded_fold_frame", ("inner",)),
        ("add_domain_fault", ("dfault",)),
    ]:
        b = _builder()
        b.add_fold_frame("seed")
        with pytest.raises(
            ValueError, match=f"{method}: the argument '{argument}' is not supported"
        ):
            getattr(b, method)(*args, **{argument: 1})


def test_fold_builder_does_not_check_that_the_referenced_frame_exists() -> None:
    """Check that the loader, not the builder, finds a missing fold frame."""
    b = _builder(data=_table_with("limb"))
    b.add_folded_foliation("limb", fold_frame="ghost")
    assert _feature(b.to_dict(), "limb")["fold_frame"] == "ghost"
    with pytest.raises(lm.EngineError, match="ghost"):
        b.check()


# --- domain faults -------------------------------------------------------------


def test_domain_fault_gives_a_handle_an_event_and_a_feature() -> None:
    """Check the handle, the history event and the entry of add_domain_fault."""
    b = _builder()
    handle = b.add_domain_fault("dfault", positive=["north"], negative=["south", "east"])
    assert isinstance(handle, lm.FeatureHandle)
    assert (handle.name, handle.kind) == ("dfault", "domain_fault")
    recipe = b.to_dict()
    assert recipe["model"]["history"] == [
        {
            "kind": "domain_fault",
            "feature": "dfault",
            "positive": ["north"],
            "negative": ["south", "east"],
        }
    ]
    assert _feature(recipe, "dfault") == {"kind": "domain_fault", "name": "dfault"}


def test_domain_fault_with_no_sides_gives_two_empty_lists() -> None:
    """Check the default of positive and negative."""
    b = _builder()
    b.add_domain_fault("dfault")
    event = b.to_dict()["model"]["history"][0]
    assert event["positive"] == []
    assert event["negative"] == []


def test_domain_fault_event_is_at_the_position_of_the_call() -> None:
    """Check that the domain fault event follows the call order."""
    b = _builder()
    b.add_fault("first", 1.0)
    b.add_domain_fault("dfault")
    b.add_fault("last", 1.0)
    assert _events(b.to_dict()) == [
        ("fault", "first"),
        ("domain_fault", "dfault"),
        ("fault", "last"),
    ]


def test_domain_fault_named_arguments_go_to_their_keys() -> None:
    """Check the keys of the named arguments of add_domain_fault."""
    b = _builder()
    b.add_fault("fault", 1.0)
    b.add_domain_fault(
        "dfault",
        data=_own(),
        interpolatortype="FDI",
        nelements=900.0,
        faults=["fault"],
        regularisation=3.0,
    )
    entry = _feature(b.to_dict(), "dfault")
    assert entry["settings"] == {
        "interpolatortype": "FDI",
        "nelements": 900.0,
        "regularisation": 3.0,
    }
    assert entry["faults"] == ["fault"]


def test_domain_fault_names_and_handles_give_equal_recipes() -> None:
    """Check scenario 8 for add_domain_fault."""

    def make(use_handle: bool) -> dict:
        b = _builder(data=_table())
        fault = b.add_fault("fault", 5.0)
        other = b.add_fault("other", 5.0)
        b.add_domain_fault(
            "dfault",
            positive=[fault if use_handle else "fault"],
            negative=[other if use_handle else "other"],
        )
        return b.to_dict()

    assert make(True) == make(False)


def test_domain_fault_side_of_wrong_type_gives_type_error() -> None:
    """Check that a side item that is no str or handle is refused."""
    with pytest.raises(TypeError, match="positive"):
        _builder().add_domain_fault("dfault", positive=[1])
    with pytest.raises(TypeError, match="negative"):
        _builder().add_domain_fault("dfault", negative=[1])


def test_domain_fault_with_a_missing_fault_is_found_by_the_loader() -> None:
    """Check that the builder does not check the sides and the loader names the fault."""
    b = _builder(data=_table_with("dfault"))
    b.add_domain_fault("dfault", positive=["ghost"])
    with pytest.raises(lm.EngineError, match="ghost"):
        b.check()


# --- abutting faults and splays ------------------------------------------------


def test_abutting_fault_adds_an_abuts_entry_on_the_fault() -> None:
    """Check the abuts key and the side of add_abutting_fault."""
    b = _builder()
    fault = b.add_fault("fault", 5.0)
    other = b.add_fault("other", 5.0)
    assert b.add_abutting_fault(fault, other) is None
    entry = _feature(b.to_dict(), "fault")
    assert entry["abuts"] == [{"fault": "other", "side": 1}]
    assert "abuts" not in _feature(b.to_dict(), "other")


def test_abutting_fault_with_positive_false_gives_side_minus_one() -> None:
    """Check the negative side."""
    b = _builder()
    b.add_fault("fault", 5.0)
    b.add_fault("other", 5.0)
    b.add_abutting_fault("fault", "other", positive=False)
    assert _feature(b.to_dict(), "fault")["abuts"] == [{"fault": "other", "side": -1}]


def test_abutting_fault_adds_no_history_event() -> None:
    """Check that add_abutting_fault leaves the history as it was."""
    b = _builder()
    b.add_fault("fault", 5.0)
    b.add_fault("other", 5.0)
    before = copy.deepcopy(b.to_dict()["model"]["history"])
    b.add_abutting_fault("fault", "other")
    assert b.to_dict()["model"]["history"] == before


def test_abutting_fault_names_and_handles_give_equal_recipes() -> None:
    """Check scenario 8 for add_abutting_fault."""

    def make(use_handle: bool) -> dict:
        b = _builder(data=_table())
        fault = b.add_fault("fault", 5.0)
        other = b.add_fault("other", 5.0)
        b.add_abutting_fault(fault if use_handle else "fault", other if use_handle else "other")
        return b.to_dict()

    assert make(True) == make(False)


def test_abutting_fault_reference_of_wrong_type_gives_type_error() -> None:
    """Check that a fault that is no str or handle is refused."""
    b = _builder()
    b.add_fault("fault", 5.0)
    with pytest.raises(TypeError, match="abutting_fault"):
        b.add_abutting_fault("fault", 1)
    with pytest.raises(TypeError, match="fault"):
        b.add_abutting_fault(1, "fault")


def test_abutting_fault_to_a_missing_fault_is_found_by_the_loader() -> None:
    """Check that the builder does not check the abutting fault and the loader names it."""
    b = _builder(data=_table())
    b.add_fault("fault", 5.0)
    b.add_abutting_fault("fault", "ghost")
    assert _feature(b.to_dict(), "fault")["abuts"] == [{"fault": "ghost", "side": 1}]
    with pytest.raises(lm.EngineError, match="ghost"):
        b.check()


def test_fault_splay_goes_to_the_splays_key() -> None:
    """Check that the splay argument of add_fault gives a list of one name."""
    b = _builder()
    main = b.add_fault("main", 5.0)
    b.add_fault("branch", 3.0, splay=main)
    b.add_fault("other", 3.0, splay="main")
    recipe = b.to_dict()
    assert _feature(recipe, "branch")["splays"] == ["main"]
    assert _feature(recipe, "other")["splays"] == ["main"]
    assert "splays" not in _feature(recipe, "main")


def test_fault_splay_of_wrong_type_gives_type_error() -> None:
    """Check that a splay that is no str or handle is refused."""
    with pytest.raises(TypeError, match="splay"):
        _builder().add_fault("branch", 3.0, splay=1)


def test_fault_splay_with_a_missing_fault_is_found_by_the_loader() -> None:
    """Check that the builder does not check the splay fault and the loader names it."""
    b = _builder(data=_table())
    b.add_fault("fault", 5.0, splay="ghost")
    with pytest.raises(lm.EngineError, match="ghost"):
        b.check()


# --- FR-008: key sets and loader ---------------------------------------------


def test_fold_raw_recipe_with_each_settings_key_loads_in_the_engine() -> None:
    """Check that a plain dict with each key of each fold kind loads (the test is valid)."""
    for kind, keys in _FOLD_KIND_KEYS.items():
        settings = {key: _FOLD_VALUES.get(key, 0.5) for key in sorted(keys)}
        model = lm.Model.from_dict(_fold_frame_recipe(kind, settings))
        assert isinstance(model, lm.Model), kind


def test_fold_key_sets_equal_the_serde_names_of_recipe_rs() -> None:
    """Check the fold key sets of the builder module against recipe.rs."""
    from loop_model_core.builder import (
        _FOLDED_FOLIATION_SETTINGS,
        _FOLDED_FRAME_SETTINGS,
        _FRAME_SETTINGS,
    )

    assert set(_FRAME_SETTINGS) == FRAME_KEYS
    assert set(_FOLDED_FOLIATION_SETTINGS) == FOLDED_FOLIATION_KEYS
    assert set(_FOLDED_FRAME_SETTINGS) == FOLDED_FRAME_KEYS
    assert len(FOLDED_FOLIATION_KEYS) == 33
    assert len(FOLDED_FRAME_KEYS) == 37


@pytest.mark.parametrize("kind", ["fold_frame", "folded_foliation", "folded_fold_frame"])
def test_fold_builder_with_each_settings_key_equals_the_raw_recipe_and_loads(kind: str) -> None:
    """Check that the builder writes each key of a fold kind as given and the engine loads it."""
    settings = {key: _FOLD_VALUES.get(key, 0.5) for key in sorted(_FOLD_KIND_KEYS[kind])}
    b = _builder(data=_table_with("frame", "target"))
    b.add_fold_frame("frame")
    if kind == "fold_frame":
        b.add_fold_frame("target", **settings)
    elif kind == "folded_foliation":
        b.add_folded_foliation("target", fold_frame="frame", **settings)
    else:
        b.add_folded_fold_frame("target", fold_frame="frame", **settings)
    entry = _feature(b.to_dict(), "target")
    assert entry["settings"] == settings
    b.check()


def test_fold_domain_and_abutting_mapping_loads_in_the_engine_with_no_solve() -> None:
    """Check that a builder of every method of story 1 and story 2 loads with no solve."""
    table = _table_with(
        "frame", "inner", "limb", "limb2", "branch", "dfault", "lower", "upper", "folded_group"
    )
    b = _builder(data=table)
    fault = b.add_fault("fault", 25.0, fault_slip_vector=[0.0, 0.0, 1.0])
    frame = b.add_fold_frame("frame", faults=[fault])
    inner = b.add_folded_fold_frame("inner")
    b.add_folded_foliation("limb", fold_frame=inner, svario=True)
    b.add_folded_foliation("limb2", faults=[fault])
    b.add_folded_foliation("folded_group", fold_frame=frame, units=["G1", "G2"])
    branch = b.add_fault("branch", 5.0, splay=fault)
    b.add_abutting_fault(branch, fault, positive=False)
    # Each history event older than the domain fault is in one list (the units
    # of the folded group too). Related faults (splay, abut) are on one side,
    # and a list holds consecutive events.
    b.add_domain_fault("dfault", positive=[fault, "G1", "G2", branch])
    b.add_foliation("strati", interpolatortype="FDI", nelements=5000.0, faults=[fault])
    lower = b.add_foliation("lower", units=[{"name": "L1", "thickness": 10.0}, "L2"])
    b.add_foliation("upper", units=[{"name": "U1", "thickness": 10.0}, "U2"])
    assert lower.name == "lower"
    # Two adjacent groups need a contact between them (plan, build notes D5):
    # an erode on each of the two younger groups.
    b.add_unconformity(lower, 5.0)
    b.add_unconformity("upper", 5.0)
    b.add_onlap_unconformity("upper", 15.0)
    recipe = b.to_dict()
    kinds = {f["kind"] for f in recipe["model"]["features"]}
    assert {
        "fault",
        "fold_frame",
        "folded_fold_frame",
        "folded_foliation",
        "domain_fault",
        "foliation",
    } <= kinds
    b.check()
    assert isinstance(lm.Model.from_dict(recipe), lm.Model)


def _display_builder() -> lm.RecipeBuilder:
    """Make a builder with a fault and a foliation for the display tests.

    Returns
    -------
    lm.RecipeBuilder
        A builder with the fault ``f``, which has three own rows and the
        method FDI, and the foliation ``s``, which has three model rows.
    """
    table = {
        "X": [100.0, 500.0, 900.0, 100.0, 500.0, 900.0],
        "Y": [100.0, 500.0, 900.0, 100.0, 100.0, 900.0],
        "Z": [100.0, 100.0, 100.0, 200.0, 200.0, 300.0],
        "feature_name": ["s", "s", "s", "f", "f", "f"],
        "val": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    }
    b = lm.RecipeBuilder(ORIGIN, MAXIMUM, data=table)
    own = {
        "X": [100.0, 500.0, 900.0],
        "Y": [100.0, 500.0, 900.0],
        "Z": [200.0, 200.0, 200.0],
        "val": [0.0, 1.0, 2.0],
    }
    with pytest.warns(UserWarning):
        b.add_fault("f", 10.0, data=own, interpolatortype="FDI")
    b.add_foliation("s")
    return b


def _display_features_table(html: str) -> str:
    """Return the table of the features, which has a ``name`` header."""
    tables = [part.split("</table>")[0] for part in html.split("<table")[1:]]
    found = [t for t in tables if "<th>name</th>" in t]
    assert len(found) == 1
    return found[0]


def test_display_repr_lists_the_box_history_and_features() -> None:
    """Check the text form of a builder with a fault and a foliation."""
    text = repr(_display_builder())
    assert text.startswith("RecipeBuilder: box (")
    assert "History (oldest first):" in text
    assert "Features:" in text
    assert "f  fault  FDI  3 rows" in text
    assert "s  foliation  engine default  3 rows" in text
    assert text.index("f  fault") < text.index("s  foliation")


def test_display_html_has_a_features_table_and_a_history_list() -> None:
    """Check the HTML form of a builder with a fault and a foliation."""
    html = _display_builder()._repr_html_()
    assert html.count("<table") <= 2
    table = _display_features_table(html)
    for header in ["name", "kind", "method", "rows"]:
        assert table.count(f"<th>{header}</th>") == 1
    rows = table.split("<tr")[1:]
    assert len(rows) == 3, "one header row and one row for each feature"
    assert ">f<" in rows[1] and "fault" in rows[1] and "FDI" in rows[1]
    assert ">s<" in rows[2] and "foliation" in rows[2]
    assert html.count("<ol") == 1


def test_display_html_escapes_feature_names() -> None:
    """Check that a feature name with ``<`` is escaped in the HTML."""
    b = _display_builder()
    b.add_foliation("a<b")
    html = b._repr_html_()
    assert "a&lt;b" in html
    assert "a<b" not in html


def test_unit_rows_of_the_model_table_keep_their_unit_and_kind() -> None:
    """Check that a model table row keeps its own ``unit`` and ``kind`` cells."""
    table = {
        "X": [1.0, 2.0],
        "Y": [1.0, 2.0],
        "Z": [1.0, 2.0],
        "feature_name": [None, "g"],
        "unit": ["a", None],
        "kind": ["value", None],
        "val": [0.0, 1.0],
    }
    b = lm.RecipeBuilder((0, 0, 0), (10, 10, 10), nsteps=(5, 5, 5), data=table)
    b.add_foliation("g", units=["a"])
    frame = b.to_dict()["model"]["data_source"]["dataframe"]
    rows = [dict(zip(frame["columns"], r)) for r in frame["data"]]
    first = next(r for r in rows if r["X"] == 1.0)
    assert first["unit"] == "a" and first["kind"] == "value", first


def test_folded_foliation_retry_after_a_bad_table_works() -> None:
    """Check that a failed table check does not claim the unit names."""
    b = lm.RecipeBuilder((0, 0, 0), (10, 10, 10), nsteps=(5, 5, 5))
    b.add_fold_frame("s1")
    with pytest.raises(ValueError, match="Z"):
        b.add_folded_foliation("s0", units=["a"], data={"X": [1.0], "Y": [1.0]})
    good = {"X": [1.0], "Y": [1.0], "Z": [1.0], "val": [0.0]}
    b.add_folded_foliation("s0", units=["a"], data=good)


def test_version_2_columns_in_the_model_table_give_a_data_error() -> None:
    """Check that the columns nx, ny and nz are not accepted (FR-007)."""
    table = _table()
    table["nx"] = table.pop("vx")
    with pytest.raises(lm.DataError, match="version 2 columns"):
        _builder(data=table)
