"""Test the recipe builder of the engine (`loop_model_core`) with a solve."""

from __future__ import annotations

import math

import numpy as np
import pytest

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

from tests.model_golden.analytic import MODELS
from tests.native.builder_golden import compare_to_reference

ORIGIN = (0.0, 0.0, 0.0)
MAXIMUM = (1000.0, 1000.0, 500.0)
NSTEPS = (28, 28, 14)
SKIPPED = pytest.mark.filterwarnings("ignore:.*skipped surfaces.*:UserWarning")


def _points(count: int, seed: int = 7) -> np.ndarray:
    """Return `count` random points inside the box."""
    rng = np.random.default_rng(seed)
    return ORIGIN + rng.random((count, 3)) * (np.asarray(MAXIMUM) - np.asarray(ORIGIN))


def _data(name: str):
    """Return the data table of an analytic model."""
    return MODELS[name]().data


def _fault_throw_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_fault_throw`."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("fault_throw"))
    profile = {
        "type": "displacement",
        "gx": {"type": "composite", "negative": {"type": "zeros"}, "positive": {"type": "ones"}},
        "gy": {"type": "ones"},
        "gz": {"type": "ones"},
        "scale": 1.0,
    }
    builder.add_fault(
        "fault",
        100.0,
        interpolatortype="FDI",
        nelements=10000,
        fault_center=[500.0, 500.0, 250.0],
        fault_normal_vector=[math.sqrt(3.0) / 2.0, 0.0, 0.5],
        fault_slip_vector=[0.5, 0.0, -math.sqrt(3.0) / 2.0],
        major_axis=2000.0,
        minor_axis=1000.0,
        intermediate_axis=2000.0,
        fault_buffer=0.2,
        fault_dip=90.0,
        fault_dip_anisotropy=0.0,
        fault_trace_anisotropy=0.0,
        force_mesh_geometry=False,
        points=False,
        steps=10,
        faultfunction=profile,
    )
    builder.add_foliation("strati", interpolatortype="FDI", nelements=10000, faults=["fault"])
    return builder


def _onlap_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_onlap_unconformity`."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("onlap_unconformity"))
    lower = builder.add_foliation(
        "lower",
        interpolatortype="FDI",
        nelements=10000,
        units=[
            {"name": "lower_0", "thickness": 100.0, "id": 0},
            {"name": "lower_1", "thickness": 100.0, "id": 1},
        ],
    )
    builder.add_foliation(
        "upper",
        interpolatortype="FDI",
        nelements=10000,
        units=[
            {"name": "upper_0", "thickness": 100.0, "id": 2},
            {"name": "upper_1", "id": 3},
        ],
    )
    builder.add_onlap_unconformity(lower, 200.0)
    return builder


def _erosional_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_erosional_unconformity`."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("erosional_unconformity"))
    builder.add_foliation(
        "lower",
        interpolatortype="FDI",
        nelements=10000,
        units=[
            {"name": "lower_0", "thickness": 1000.0, "id": 0},
            {"name": "lower_1", "id": 1},
        ],
    )
    upper = builder.add_foliation(
        "upper",
        interpolatortype="FDI",
        nelements=10000,
        units=[
            {"name": "upper_0", "thickness": 100.0, "id": 2},
            {"name": "upper_1", "id": 3},
        ],
    )
    builder.add_unconformity(upper, 300.0)
    return builder


@SKIPPED
def test_scenario_1_an_fault_throw_matches_the_reference(tmp_path, monkeypatch) -> None:
    """Check that the builder of `an_fault_throw` builds the reference and writes no file."""
    monkeypatch.chdir(tmp_path)
    model = _fault_throw_builder().build(threads=1)
    assert compare_to_reference(model, "an_fault_throw") == []
    assert list(tmp_path.iterdir()) == []


@SKIPPED
def test_scenario_3_a_built_model_does_not_change_with_the_builder() -> None:
    """Check that a change of the builder after `build` leaves the first model as it was."""
    builder = _fault_throw_builder()
    first = builder.build(threads=1)
    points = _points(200)
    before = first.evaluate("strati", points)
    builder.add_foliation(
        "extra",
        data={
            "X": [100.0, 300.0, 500.0, 700.0, 100.0],
            "Y": [100.0, 300.0, 500.0, 700.0, 500.0],
            "Z": [50.0, 50.0, 50.0, 50.0, 50.0],
            "val": [0.0, 0.0, 0.0, 0.0, float("nan")],
            "nx": [float("nan")] * 4 + [0.0],
            "ny": [float("nan")] * 4 + [0.0],
            "nz": [float("nan")] * 4 + [1.0],
        },
    )
    second = builder.build(threads=1)
    assert np.array_equal(first.evaluate("strati", points), before)
    assert np.array_equal(second.evaluate("strati", points), before)


@SKIPPED
def test_scenario_3_a_changed_data_does_not_change_the_first_model() -> None:
    """Check that new data in the builder leaves the first model as it was."""
    builder = _fault_throw_builder()
    first = builder.build(threads=1)
    points = _points(200)
    before = first.evaluate("strati", points)
    builder.add_foliation(
        "second",
        data={
            "X": [100.0, 500.0, 900.0, 500.0],
            "Y": [500.0, 100.0, 500.0, 900.0],
            "Z": [50.0, 50.0, 50.0, 50.0],
            "val": [0.0, 0.0, 0.0, 1.0],
        },
    )
    builder.build(threads=1)
    assert np.array_equal(first.evaluate("strati", points), before)


@SKIPPED
def test_sc004_dict_and_file_round_trips_give_equal_values(tmp_path) -> None:
    """Check that `build`, a dict round trip and a file round trip agree at 1,000 points."""
    builder = _fault_throw_builder()
    built = builder.build(threads=1)
    from_dict = lm.Model.from_dict(builder.to_dict(), threads=1)
    from_dict.update()
    path = tmp_path / "recipe.yaml"
    builder.save(path)
    from_file = lm.Model.from_file(path, threads=1)
    from_file.update()
    points = _points(1000)
    want = built.evaluate("strati", points)
    assert np.max(np.abs(from_dict.evaluate("strati", points) - want)) == 0.0
    assert np.max(np.abs(from_file.evaluate("strati", points) - want)) == 0.0


def test_scenario_5_a_missing_fault_feature_is_named_by_check() -> None:
    """Check that `check` gives the loader error that names the fault and the feature."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("fault_throw"))
    builder.add_foliation("strati", faults=["no_such_fault"])
    with pytest.raises(lm.EngineError, match=r"(?s)(?=.*strati)(?=.*no_such_fault)"):
        builder.check()


def test_scenario_5_a_valid_builder_passes_check() -> None:
    """Check that `check` returns None for a valid builder."""
    assert _fault_throw_builder().check() is None


@SKIPPED
def test_scenario_6_nelements_goes_to_the_recipe_and_both_build() -> None:
    """Check that `nelements` is in the recipe only when given, and that both recipes build."""
    data = _data("onlap_unconformity")
    data = data[data["feature_name"] == "lower"]
    plain = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=data)
    plain.add_foliation("lower")
    sized = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=data)
    sized.add_foliation("lower", nelements=500)
    assert "nelements" not in plain.to_dict()["model"]["features"][0].get("settings", {})
    assert sized.to_dict()["model"]["features"][0]["settings"]["nelements"] == 500
    plain.build(threads=1)
    sized.build(threads=1)


@SKIPPED
def test_scenario_7_an_onlap_unconformity_matches_the_reference() -> None:
    """Check that the onlap builder agrees with the reference of `an_onlap_unconformity`."""
    model = _onlap_builder().build(threads=1)
    assert compare_to_reference(model, "an_onlap_unconformity", ids=True) == []


@SKIPPED
def test_scenario_7_an_erosional_unconformity_matches_the_reference() -> None:
    """Check that the erode builder agrees with the reference of `an_erosional_unconformity`."""
    with pytest.warns(UserWarning, match="upper_0"):
        model = _erosional_builder().build(threads=1)
    assert compare_to_reference(model, "an_erosional_unconformity", ids=True) == []


@SKIPPED
@pytest.mark.golden_slow
def test_sc004_one_million_rows() -> None:
    """Check that `build` and a dict round trip agree for a table of 1,000,000 rows."""
    count = 1_000_000
    rng = np.random.default_rng(2024)
    x = rng.random((count, 3)) * np.asarray(MAXIMUM)
    table = {
        "X": x[:, 0],
        "Y": x[:, 1],
        "Z": x[:, 2],
        "val": x[:, 2],
    }
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=(5, 5, 5))
    builder.add_foliation("strati", data=table)
    built = builder.build(threads=1)
    again = lm.Model.from_dict(builder.to_dict(), threads=1)
    again.update()
    points = _points(1000)
    assert (
        np.max(np.abs(again.evaluate("strati", points) - built.evaluate("strati", points))) == 0.0
    )
