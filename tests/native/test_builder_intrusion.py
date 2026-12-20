"""Test `RecipeBuilder.add_intrusion` of the engine (`loop_model_core`).

The case is the tabular sill of ``packages/loop_model_core/tests/intrusion.rs``:
a flat host with one unit, and a sill with rows of the kinds ``contact``,
``inside`` and ``outside``. The tests compare the model of the builder with the
model of a version 3 recipe mapping that the test writes by hand (spec 032,
story 3, SC-005).
"""

from __future__ import annotations

import copy
import math
from typing import Any

import numpy as np
import pytest

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

ORIGIN = (0.0, 0.0, 0.0)
MAXIMUM = (1000.0, 1000.0, 1000.0)
NSTEPS = (40, 40, 40)
FEATURE = "sill_feature"
HOST = "host"
DIRECTION = [1.0, 0.0, 0.0]
CENTRE = [500.0, 500.0, 500.0]
LENGTH = 600.0
WIDTH = 400.0
THICKNESS = 50.0
SHAPE = {
    "type": "tabular",
    "centre": CENTRE,
    "length": LENGTH,
    "width": WIDTH,
    "thickness": THICKNESS,
}
# The ids of the units of the host and of the sill.
HOST_ID = 1
SILL_ID = 2
# The maximum difference between two models that have the same recipe.
TOLERANCE = 1e-9
# The v1 arguments that the engine intrusion does not support.
FRAME_ARGUMENTS = [
    "intrusion_frame_name",
    "intrusion_frame_parameters",
    "intrusion_lateral_extent_model",
    "intrusion_vertical_extent_model",
    "geometric_scaling_parameters",
]


class _Lcg:
    """A simple generator of numbers in [0, 1): a linear congruential generator.

    It makes the same numbers as the generator of ``intrusion.rs``.
    """

    def __init__(self, seed: int) -> None:
        self._state = seed

    def next(self) -> float:
        """Return the next number."""
        self._state = (self._state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        return (self._state >> 11) / float(1 << 53)


def _host_rows() -> dict[str, list[float | None]]:
    """Return the rows of the host: flat layers, value ``z - 500``, normal up.

    A row has the value and the normal, so the builder makes one value row and
    one orientation row of it.
    """
    rows: dict[str, list[float | None]] = {k: [] for k in ("X", "Y", "Z", "val", "nx", "ny", "nz")}
    for x in (100.0, 500.0, 900.0):
        for y in (100.0, 500.0, 900.0):
            for z in (200.0, 500.0, 800.0):
                for key, value in zip(rows, (x, y, z, z - 500.0, 0.0, 0.0, 1.0)):
                    rows[key].append(value)
    return rows


def _plan_point(rho: float, angle: float, z: float) -> list[float]:
    """Return the point of the plan with the sill coordinate `rho` at height `z`."""
    return [
        CENTRE[0] + rho * 0.5 * LENGTH * math.cos(angle),
        CENTRE[1] + rho * 0.5 * WIDTH * math.sin(angle),
        z,
    ]


def _sill_points(contacts: int, inside: int, outside: int) -> list[tuple[str, list[float]]]:
    """Return the rows of the sill as ``(kind, point)``."""
    rng = _Lcg(12345)
    rows: list[tuple[str, list[float]]] = []
    half = THICKNESS / 2.0
    tau = 2.0 * math.pi
    faces = contacts * 7 // 20
    for i in range(contacts):
        angle = tau * rng.next()
        if i < 2 * faces:
            rho = math.sqrt(rng.next())
            z = CENTRE[2] + half if i % 2 == 0 else CENTRE[2] - half
            point = _plan_point(rho, angle, z)
        else:
            point = _plan_point(1.0, angle, CENTRE[2] + half * (2.0 * rng.next() - 1.0))
        rows.append(("contact", point))
    for _ in range(inside):
        rho = 0.8 * math.sqrt(rng.next())
        z = CENTRE[2] + 14.0 * (2.0 * rng.next() - 1.0)
        rows.append(("inside", _plan_point(rho, tau * rng.next(), z)))
    for i in range(outside):
        angle = tau * rng.next()
        if i % 2 == 0:
            dz = 100.0 + 200.0 * rng.next()
            z = CENTRE[2] + dz if i % 4 == 0 else CENTRE[2] - dz
            point = _plan_point(0.8 * math.sqrt(rng.next()), angle, z)
        else:
            point = _plan_point(
                1.33,
                math.copysign(1.0, math.cos(angle)) * 0.2,
                CENTRE[2] + 25.0 * (rng.next() - 0.5),
            )
        rows.append(("outside", point))
    return rows


def _sill_table() -> dict[str, list[Any]]:
    """Return the data of the sill as columns: X, Y, Z, val and kind."""
    table: dict[str, list[Any]] = {k: [] for k in ("X", "Y", "Z", "val", "kind")}
    for kind, (x, y, z) in _sill_points(200, 20, 20):
        for key, value in zip(table, (x, y, z, 0.0 if kind == "contact" else None, kind)):
            table[key].append(value)
    return table


def _points(count: int, seed: int = 7) -> np.ndarray:
    """Return `count` random points inside the box."""
    rng = np.random.default_rng(seed)
    return np.asarray(ORIGIN) + rng.random((count, 3)) * (np.asarray(MAXIMUM) - np.asarray(ORIGIN))


def _host_builder() -> lm.RecipeBuilder:
    """Make a builder that has the host group and no intrusion."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS)
    builder.add_foliation(
        HOST,
        nelements=1000,
        units=[{"name": "strat", "id": HOST_ID}],
        data=_host_rows(),
    )
    return builder


def _intrusion_builder(**arguments: Any) -> lm.RecipeBuilder:
    """Make the builder of the sill: the host group and the intrusion."""
    builder = _host_builder()
    arguments.setdefault("data", _sill_table())
    builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, **arguments)
    return builder


def _hand_recipe() -> dict[str, Any]:
    """Write the version 3 recipe of the sill as a mapping, with no builder."""
    host = _host_rows()
    columns = ["unit", "kind", "X", "Y", "Z", "val", "nx", "ny", "nz"]
    rows: list[list[Any]] = []
    for i in range(len(host["X"])):
        x, y, z = host["X"][i], host["Y"][i], host["Z"][i]
        rows.append(["strat", "value", x, y, z, host["val"][i], None, None, None])
        rows.append(["strat", "orientation", x, y, z, None, 0.0, 0.0, 1.0])
    for kind, (x, y, z) in _sill_points(200, 20, 20):
        value = 0.0 if kind == "contact" else None
        rows.append(["sill", kind, x, y, z, value, None, None, None])
    return {
        "schema": "LoopStructural.GeologicalModelRecipe",
        "version": 3,
        "model": {
            "bounding_box": {
                "origin": list(ORIGIN),
                "maximum": list(MAXIMUM),
                "nsteps": list(NSTEPS),
            },
            "data_source": {"kind": "inline", "dataframe": {"columns": columns, "data": rows}},
            "history": [
                {
                    "kind": "unit",
                    "name": "strat",
                    "id": HOST_ID,
                    "group": {"name": HOST, "settings": {"nelements": 1000}},
                },
                {"kind": "intrusion", "name": "sill", "feature": FEATURE, "id": SILL_ID},
            ],
            "features": [
                {
                    "kind": "intrusion",
                    "name": FEATURE,
                    "host": HOST,
                    "direction": DIRECTION,
                    "shape": copy.deepcopy(SHAPE),
                }
            ],
        },
    }


def _built(recipe: dict[str, Any]) -> lm.Model:
    """Make the model of a recipe mapping and solve it."""
    model = lm.Model.from_dict(recipe)
    model.update()
    return model


def test_hand_written_recipe_builds() -> None:
    """The recipe of the test builds in the engine and has a sill unit."""
    model = _built(_hand_recipe())
    centre = np.asarray([CENTRE])
    assert int(model.unit_ids(centre)[0]) == SILL_ID
    assert float(model.evaluate(FEATURE, centre)[0]) < 0.0


def test_builder_model_equals_recipe_model() -> None:
    """The builder model and the model of the recipe have the same values and ids."""
    builder = _intrusion_builder(id=SILL_ID)
    from_builder = builder.build()
    from_recipe = _built(_hand_recipe())
    points = _points(1000)
    difference = np.abs(
        from_builder.evaluate(FEATURE, points) - from_recipe.evaluate(FEATURE, points)
    )
    assert difference.max() <= TOLERANCE
    assert np.array_equal(from_builder.unit_ids(points), from_recipe.unit_ids(points))


def test_to_dict_has_feature_and_event_in_call_order() -> None:
    """The mapping has the feature entry and the history event of the intrusion."""
    recipe = _intrusion_builder().to_dict()
    entry = {
        "kind": "intrusion",
        "name": FEATURE,
        "host": HOST,
        "direction": DIRECTION,
        "shape": SHAPE,
    }
    event = {"kind": "intrusion", "name": "sill", "feature": FEATURE}
    assert recipe["model"]["features"] == [entry]
    history = recipe["model"]["history"]
    assert [e["kind"] for e in history] == ["unit", "intrusion"]
    assert history[1] == event


def test_feature_name_default_and_keyword() -> None:
    """The feature name is the event name and ``_feature``, or the keyword."""
    first = _host_builder()
    first.add_intrusion("sill", HOST, DIRECTION, SHAPE)
    assert first.to_dict()["model"]["features"][0]["name"] == FEATURE
    second = _host_builder()
    second.add_intrusion("dyke", HOST, DIRECTION, SHAPE, feature_name="dyke_f")
    recipe = second.to_dict()["model"]
    assert recipe["features"][0]["name"] == "dyke_f"
    assert recipe["history"][-1]["feature"] == "dyke_f"


@pytest.mark.parametrize("argument", FRAME_ARGUMENTS)
def test_frame_argument_is_not_supported(argument: str) -> None:
    """A v1 frame or extent argument raises a `ValueError` with the usual text."""
    builder = _host_builder()
    with pytest.raises(
        ValueError,
        match=f"add_intrusion: the argument '{argument}' is not supported by the engine",
    ):
        builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, **{argument: None})


def test_unknown_argument_is_a_type_error() -> None:
    """An unknown keyword raises a `TypeError`."""
    builder = _host_builder()
    with pytest.raises(TypeError, match="unknown argument"):
        builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, not_an_argument=1)


def test_host_can_be_a_handle() -> None:
    """The handle of `add_foliation` is accepted as the host."""
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, nsteps=NSTEPS)
    handle = builder.add_foliation(HOST, units=[{"name": "strat", "id": HOST_ID}])
    builder.add_intrusion("sill", handle, DIRECTION, SHAPE)
    entry = builder.to_dict()["model"]["features"][0]
    assert entry["kind"] == "intrusion"
    assert entry["host"] == HOST


def test_event_name_is_claimed() -> None:
    """The event name cannot be used again by a later feature."""
    builder = _host_builder()
    builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, data=_sill_table())
    with pytest.raises(ValueError, match="already used"):
        builder.add_foliation("sill", data=_host_rows())


def test_options_go_to_the_feature_entry_and_the_event() -> None:
    """Screening, anisotropy and settings go to the entry; colour, id and truncates to the event."""
    builder = _host_builder()
    builder.add_fault("fault", 25.0)
    builder.add_intrusion(
        "sill",
        HOST,
        DIRECTION,
        SHAPE,
        screening=0.5,
        anisotropy=[1.0, 2.0, 3.0],
        nelements=500,
        colour="#aa0000",
        id=SILL_ID,
        truncates=["fault"],
        data=_sill_table(),
    )
    model = builder.to_dict()["model"]
    entry = next(f for f in model["features"] if f["name"] == FEATURE)
    assert entry["screening"] == 0.5
    assert entry["anisotropy"] == [1.0, 2.0, 3.0]
    assert entry["settings"] == {"nelements": 500}
    event = model["history"][-1]
    assert event["colour"] == "#aa0000"
    assert event["id"] == SILL_ID
    assert event["truncates"] == ["fault"]
    builder.check()


def test_rows_have_unit_and_no_feature_name() -> None:
    """The inline rows of the intrusion have the unit and no feature name."""
    builder = _host_builder()
    builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, data=_sill_table())
    frame = builder.to_dict()["model"]["data_source"]["dataframe"]
    columns = frame["columns"]
    units = [row[columns.index("unit")] for row in frame["data"]]
    names = [row[columns.index("feature_name")] for row in frame["data"]]
    sill_rows = [i for i, unit in enumerate(units) if unit == "sill"]
    assert len(sill_rows) == len(_sill_table()["X"])
    assert all(names[i] is None or names[i] != names[i] for i in sill_rows)


def test_shape_and_feature_name_are_checked() -> None:
    """A shape that is not a mapping is a `TypeError`; a feature name equal to the name is not."""
    builder = _host_builder()
    with pytest.raises(TypeError, match="shape"):
        builder.add_intrusion("sill", HOST, DIRECTION, [1, 2, 3])  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="feature_name"):
        builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, feature_name="sill")


def test_feature_name_type_is_checked_first() -> None:
    """A feature name that is not a str is a `TypeError` that names `feature_name`."""
    builder = _host_builder()
    with pytest.raises(TypeError, match="argument 'feature_name' must be a str"):
        builder.add_intrusion("sill", HOST, DIRECTION, SHAPE, feature_name=5)  # type: ignore[arg-type]


def test_event_name_of_an_intrusion_names_the_intrusion() -> None:
    """A unit that takes the name of an intrusion event says that the intrusion uses it."""
    builder = _intrusion_builder()
    with pytest.raises(ValueError, match="already used by the intrusion event 'sill'"):
        builder.add_foliation("g", units=["sill"])


@pytest.mark.parametrize("suffix", [".json", ".yaml"])
def test_save_round_trip_of_an_intrusion(tmp_path: Any, suffix: str) -> None:
    """The file of an intrusion builder loads to the same recipe as the mapping."""
    builder = _intrusion_builder()
    path = tmp_path / f"model{suffix}"
    builder.save(path)
    loaded = lm.Model.from_file(path)
    assert loaded.recipe == lm.Model.from_dict(builder.to_dict()).recipe


def test_repr_shows_the_intrusion_and_its_rows() -> None:
    """The text of the builder has the intrusion event, its feature and the row count."""
    builder = _intrusion_builder()
    text = repr(builder)
    rows = len(_sill_table()["X"])
    assert "intrusion sill" in text
    assert "sill_feature  intrusion" in text
    assert f"{rows} rows" in text
