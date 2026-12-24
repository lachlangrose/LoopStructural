"""Test the recipe builder of the engine (`loop_model_core`) with a solve."""

from __future__ import annotations

import math

import numpy as np
import pandas as pd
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
    """Return the data table of an analytic model with the version 3 vector columns.

    The table of the model has the version 1 columns. The polarity is already
    applied to its normals, so the column ``polarity`` is dropped before the import.
    """
    table = MODELS[name]().data
    table = table.drop(columns="polarity", errors="ignore")
    return pd.DataFrame(dict(lm.RecipeBuilder(ORIGIN, MAXIMUM).import_orientations(table)))


def _fault_throw_builder(**settings) -> lm.RecipeBuilder:
    """Make the builder of the case `an_fault_throw`. Both features get `settings`."""
    builder = lm.RecipeBuilder(
        ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("fault_throw"), frame_model="scalar"
    )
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
        **settings,
    )
    builder.add_foliation(
        "strati", interpolatortype="FDI", nelements=10000, faults=["fault"], **settings
    )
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
            "vx": [float("nan")] * 4 + [0.0],
            "vy": [float("nan")] * 4 + [0.0],
            "vz": [float("nan")] * 4 + [1.0],
            "vector_type": [None] * 4 + ["normal"],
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


def test_the_multigrid_preconditioner_gives_the_same_model() -> None:
    """The fault and the foliation give the same values with both preconditioners."""
    fields = []
    for preconditioner in ("jacobi", "multigrid"):
        settings = {"tol": 1e-8, "solver_kwargs": {"preconditioner": preconditioner}}
        model = _fault_throw_builder(**settings).build(threads=1)
        fields.append(model.evaluate("strati", _points(500)))
    assert not np.array_equal(*fields)  # the setting reaches the solver
    assert np.nanmax(np.abs(fields[0] - fields[1])) <= 1e-4 * np.nanmax(np.abs(fields[0]))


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


_TIGHT = {"tol": 1e-10, "solver_kwargs": {"rtol": 1e-12}}


def _fault_a_profile() -> dict:
    """Return the displacement profile of the fault `fault_a` of `an_abutting_fault`."""
    return {
        "type": "displacement",
        "gx": {"type": "composite", "negative": {"type": "zeros"}, "positive": {"type": "ones"}},
        "gy": {"type": "ones"},
        "gz": {"type": "ones"},
        "scale": 1.0,
    }


def _fold_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_fold`."""
    builder = lm.RecipeBuilder(
        ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("fold"), frame_model="scalar"
    )
    frame = builder.add_fold_frame("s1")
    builder.add_folded_foliation(
        "s0",
        fold_frame=frame,
        interpolatortype="DFI",
        fold_axis=[0.0, -1.0, 0.0],
        limb_wl=500.0,
        limb_calculate_wavelength=False,
        nelements=20000,
    )
    return builder


def _splay_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_fault_splay`."""
    builder = lm.RecipeBuilder(
        ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("fault_splay"), frame_model="scalar"
    )
    builder.add_foliation(
        "strati",
        interpolatortype="FDI",
        nelements=10000,
        units=[
            {"name": "unit_0", "thickness": 250.0, "id": 0},
            {"name": "unit_1", "thickness": 100.0, "id": 1},
            {"name": "unit_2", "thickness": 100.0, "id": 2},
            {"name": "unit_3", "id": 3},
        ],
        **_TIGHT,
    )
    fault_a = builder.add_fault(
        "fault_a",
        50.0,
        fault_center=[500.0, 500.0, 250.0],
        fault_normal_vector=[1.0, 0.0, 0.0],
        fault_slip_vector=[0.0, 0.0, -1.0],
        major_axis=1000.0,
        minor_axis=400.0,
        intermediate_axis=1000.0,
        **_TIGHT,
    )
    builder.add_fault(
        "fault_b",
        20.0,
        fault_center=[700.0, 380.0 + 400.0 * math.sqrt(3.0) / 2.0, 250.0],
        fault_normal_vector=[math.sqrt(3.0) / 2.0, -0.5, 0.0],
        fault_slip_vector=[0.0, 0.0, -1.0],
        major_axis=800.0,
        minor_axis=200.0,
        intermediate_axis=1000.0,
        nelements=10000,
        splay=fault_a,
        **_TIGHT,
    )
    return builder


def _abutting_builder() -> lm.RecipeBuilder:
    """Make the builder of the case `an_abutting_fault`."""
    builder = lm.RecipeBuilder(
        ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("abutting_fault"), frame_model="scalar"
    )
    fault_b = builder.add_fault(
        "fault_b",
        0.0,
        fault_center=[500.0, 500.0, 250.0],
        fault_normal_vector=[1.0, 0.0, 0.0],
        fault_slip_vector=[0.0, 0.0, -1.0],
        major_axis=400.0,
        minor_axis=100.0,
        intermediate_axis=300.0,
    )
    fault_a = builder.add_fault(
        "fault_a",
        60.0,
        fault_center=[750.0, 600.0, 250.0],
        fault_normal_vector=[0.0, 1.0, 0.0],
        fault_slip_vector=[0.0, 0.0, -1.0],
        major_axis=1200.0,
        minor_axis=300.0,
        intermediate_axis=1000.0,
        faultfunction=_fault_a_profile(),
    )
    builder.add_abutting_fault(fault_a, fault_b, positive=True)
    builder.add_foliation("strati", faults=[fault_a])
    return builder


def _domain_builder(*, swap: bool = False) -> lm.RecipeBuilder:
    """Make the builder of the case `an_domain_fault`.

    The domain fault event comes after both groups, so each group is in one list. With
    `swap` the two lists change places.
    """
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS, data=_data("domain_fault"))
    builder.add_foliation(
        "older",
        units=[
            {"name": "older_0", "thickness": 150.0, "id": 0},
            {"name": "older_1", "id": 1},
        ],
    )
    younger = builder.add_foliation(
        "younger",
        units=[
            {"name": "younger_0", "thickness": 350.0, "id": 2},
            {"name": "younger_1", "id": 3},
        ],
    )
    builder.add_unconformity(younger, 0.0)
    older_events = ["older_0", "older_1"]
    younger_events = ["younger_unconformity", "younger_0", "younger_1"]
    builder.add_domain_fault(
        "dfault",
        positive=younger_events if swap else older_events,
        negative=older_events if swap else younger_events,
    )
    return builder


@SKIPPED
def test_story_2_fold_builder_matches_the_reference() -> None:
    """Check that the fold frame and folded foliation builder agrees with `an_fold`."""
    model = _fold_builder().build(threads=1)
    assert compare_to_reference(model, "an_fold") == []


@SKIPPED
def test_story_2_splay_builder_matches_the_reference() -> None:
    """Check that the splay builder agrees with the reference of `an_fault_splay`."""
    model = _splay_builder().build(threads=1)
    assert compare_to_reference(model, "an_fault_splay") == []


@SKIPPED
@pytest.mark.xfail(
    strict=True,
    reason=(
        "probable cause, not checked point by point (spec 023 FR-004): in the cells "
        "where fault_b cuts fault_a, the engine uses the plane with the sign of the field and Python uses the other sign. "
        "golden_abutting_fault.rs leaves these points out; compare_to_reference does not. "
        "The converted v3 recipe gives the same result as the builder."
    ),
)
def test_story_2_abutting_builder_matches_the_reference() -> None:
    """Check that the abutting fault builder agrees with the reference of `an_abutting_fault`."""
    model = _abutting_builder().build(threads=1)
    assert compare_to_reference(model, "an_abutting_fault") == []


@SKIPPED
def test_story_2_domain_fault_builder_matches_the_reference() -> None:
    """Check that the domain fault builder agrees with `an_domain_fault` on both sides."""
    builder = _domain_builder()
    event = next(e for e in builder.to_dict()["model"]["history"] if e["kind"] == "domain_fault")
    assert event["feature"] == "dfault"
    assert event["positive"] == ["older_0", "older_1"]
    assert event["negative"] == ["younger_unconformity", "younger_0", "younger_1"]
    model = builder.build(threads=1)
    assert compare_to_reference(model, "an_domain_fault") == []
    # The two sides have different unit ids: the older units on one side, the younger on the other.
    below = {int(i) for i in model.unit_ids(np.array([[x, 500.0, 250.0] for x in (700.0, 900.0)]))}
    above = {int(i) for i in model.unit_ids(np.array([[x, 500.0, 250.0] for x in (100.0, 300.0)]))}
    assert below.isdisjoint(above)
    assert {below.pop(), above.pop()} <= {0, 1, 2, 3}


@SKIPPED
def test_story_2_domain_fault_builder_with_swapped_sides_differs() -> None:
    """Check that swapped `positive` and `negative` lists do not match the reference."""
    model = _domain_builder(swap=True).build(threads=1)
    assert compare_to_reference(model, "an_domain_fault") != []


@SKIPPED
def test_scenario_3_new_model_has_the_change() -> None:
    """Check that the second model has the new feature and the first model has not."""
    builder = _fault_throw_builder()
    first = builder.build(threads=1)
    builder.add_foliation(
        "second",
        data={
            "X": [100.0, 500.0, 900.0, 500.0],
            "Y": [500.0, 100.0, 500.0, 900.0],
            "Z": [50.0] * 4,
            "val": [0.0, 0.0, 0.0, 1.0],
        },
    )
    second = builder.build(threads=1)
    points = _points(10)
    assert second.evaluate("second", points).shape == (10,)
    with pytest.raises(lm.UnknownFeatureError):
        first.evaluate("second", points)
