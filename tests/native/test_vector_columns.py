"""Test the vector columns of a version 3 table (spec 033).

A version 3 table stores each orientation as ``vx``, ``vy``, ``vz`` and a
``vector_type`` column (``normal``, ``gradient`` or ``tangent``). The tests
cover the load, the load errors, the builder setters, and the import and the
export of strike and dip.
"""

from __future__ import annotations

import copy
import csv
import math
from pathlib import Path
from typing import Any

import numpy as np
import pytest

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

NAN = float("nan")
ORIGIN = (0.0, 0.0, 0.0)
MAXIMUM = (1000.0, 1000.0, 500.0)
CASES = Path(__file__).resolve().parents[1] / "model_golden" / "cases"
CASE_NAMES = sorted(p.name for p in CASES.iterdir() if (p / "data.csv").is_file())
# The columns that a setter call writes. The table of a setter has no other.
SETTER_COLUMNS = {"X", "Y", "Z", "feature_name", "vx", "vy", "vz", "vector_type", "w"}
# A vector that the flat value rows do not agree with, so the row changes the result.
TILTED = (0.3, 0.0, 1.0)
TYPE_ORDER = {"normal": 0, "gradient": 1, "tangent": 2}


# --- helpers --------------------------------------------------------------------


def _builder(**kwargs: Any) -> Any:
    """Make a builder of the standard box with a small mesh.

    Returns
    -------
    RecipeBuilder
        A builder with the box (0, 0, 0)-(1000, 1000, 500).
    """
    kwargs.setdefault("nsteps", (8, 8, 6))
    return lm.RecipeBuilder(ORIGIN, MAXIMUM, **kwargs)


def _plane_table(
    vector: tuple[float, float, float] | None = TILTED,
    vector_type: Any = "absent",
) -> dict[str, list[Any]]:
    """Make a table of one feature ``strati``: four value rows and one vector row.

    Parameters
    ----------
    vector : tuple of float or None
        The vector of the last row. None gives no vector row.
    vector_type : object
        The ``vector_type`` cell of the vector row. The text ``"absent"`` gives
        a table with no ``vector_type`` column.

    Returns
    -------
    dict
        The columns of the table.
    """
    points = [(100.0, 100.0), (900.0, 100.0), (100.0, 900.0), (900.0, 900.0)]
    table: dict[str, list[Any]] = {
        "X": [p[0] for p in points],
        "Y": [p[1] for p in points],
        "Z": [100.0] * 4,
        "feature_name": ["strati"] * 4,
        "val": [0.0] * 4,
        "vx": [NAN] * 4,
        "vy": [NAN] * 4,
        "vz": [NAN] * 4,
    }
    if vector is not None:
        for key, value in zip(("X", "Y", "Z"), (500.0, 500.0, 150.0)):
            table[key].append(value)
        table["feature_name"].append("strati")
        table["val"].append(NAN)
        for key, value in zip(("vx", "vy", "vz"), vector):
            table[key].append(value)
    if not (isinstance(vector_type, str) and vector_type == "absent"):
        table["vector_type"] = [None] * 4
        if vector is not None:
            table["vector_type"].append(vector_type)
    return table


def _recipe(table: dict[str, list[Any]]) -> dict[str, Any]:
    """Make a recipe of one foliation ``strati`` with an inline table.

    The table does not pass through the builder, so the engine check is the
    only check.

    Parameters
    ----------
    table : dict
        The columns of the inline table.

    Returns
    -------
    dict
        The recipe mapping.
    """
    builder = _builder()
    builder.add_foliation("strati", nelements=1000)
    recipe = builder.to_dict()
    names = list(table)
    count = len(next(iter(table.values())))
    rows = [
        [None if _empty(table[name][i]) else table[name][i] for name in names] for i in range(count)
    ]
    recipe["model"]["data_source"] = {
        "kind": "inline",
        "dataframe": {"columns": names, "data": rows},
    }
    return recipe


def _solve(table: dict[str, list[Any]]) -> np.ndarray:
    """Load a table, solve the model and return the values of ``strati``.

    Parameters
    ----------
    table : dict
        The columns of the inline table.

    Returns
    -------
    numpy.ndarray
        The values at three fixed points.
    """
    model = lm.Model.from_dict(_recipe(table))
    model.update()
    points = np.array([[200.0, 300.0, 120.0], [600.0, 500.0, 160.0], [800.0, 800.0, 90.0]])
    return np.asarray(model.evaluate("strati", points))


def _load_error(table: dict[str, list[Any]]) -> str:
    """Return the text of the ``DataError`` that the load of a table gives.

    Parameters
    ----------
    table : dict
        The columns of the inline table.

    Returns
    -------
    str
        The error text.
    """
    with pytest.raises(lm.DataError) as info:
        lm.Model.from_dict(_recipe(table))
    return str(info.value)


def _assert_used(result: np.ndarray) -> None:
    """Check that a vector row changed the solved values."""
    assert not np.array_equal(result, _solve(_plane_table(vector=None)))


def _rows(recipe: dict[str, Any]) -> list[dict[str, Any]]:
    """Return the rows of the inline table of a recipe as dictionaries."""
    frame = recipe["model"]["data_source"]["dataframe"]
    return [dict(zip(frame["columns"], row)) for row in frame["data"]]


def _empty(value: object) -> bool:
    """Check that a cell is empty (None or NaN)."""
    return value is None or (isinstance(value, float) and math.isnan(value))


def _equal(left: Any, right: Any) -> bool:
    """Compare two nested values, with NaN equal to NaN."""
    if isinstance(left, float) and isinstance(right, float):
        return left == right or (math.isnan(left) and math.isnan(right))
    if isinstance(left, dict) and isinstance(right, dict):
        return left.keys() == right.keys() and all(_equal(left[k], right[k]) for k in left)
    if isinstance(left, (list, tuple)) and isinstance(right, (list, tuple)):
        return len(left) == len(right) and all(_equal(a, b) for a, b in zip(left, right))
    return bool(left == right)


def _read_case(name: str) -> dict[str, list[Any]]:
    """Read the ``data.csv`` of a golden case as columns.

    Parameters
    ----------
    name : str
        The case folder name.

    Returns
    -------
    dict
        An empty cell is NaN, a number is a float and other text stays text.
    """
    with open(CASES / name / "data.csv", newline="") as handle:
        reader = csv.reader(handle)
        names = next(reader)
        columns: dict[str, list[Any]] = {n: [] for n in names}
        for row in reader:
            for n, cell in zip(names, row):
                if cell == "":
                    columns[n].append(NAN)
                    continue
                try:
                    columns[n].append(float(cell))
                except ValueError:
                    columns[n].append(cell)
    return columns


# --- story 1: the vector columns ----------------------------------------------------


def test_scenario_1_no_vector_type_column_gives_normals() -> None:
    """Check that a table with no ``vector_type`` column has normal rows."""
    plain = _solve(_plane_table())
    _assert_used(plain)
    np.testing.assert_array_equal(plain, _solve(_plane_table(vector_type="normal")))


def test_scenario_2_gradient_row_is_loaded_and_kept() -> None:
    """Check that a gradient row loads and keeps its type in the recipe."""
    _assert_used(_solve(_plane_table(vector_type="gradient")))
    model = lm.Model.from_dict(_recipe(_plane_table(vector_type="gradient")))
    rows = _rows(model.recipe)
    assert [r["vector_type"] for r in rows if not _empty(r["vx"])] == ["gradient"]


def test_scenario_3_tangent_row_is_loaded_and_kept() -> None:
    """Check that a tangent row loads and keeps its type in the recipe.

    The flat value rows give a field with a zero gradient, which meets a tangent
    constraint exactly. So the check is that the tangent row does not solve as a
    normal row of the same vector.
    """
    vector = (1.0, 0.0, 0.5)
    table = _plane_table(vector=vector, vector_type="tangent")
    normal = _solve(_plane_table(vector=vector, vector_type="normal"))
    _assert_used(normal)
    assert not np.array_equal(_solve(table), normal)
    model = lm.Model.from_dict(_recipe(table))
    rows = _rows(model.recipe)
    assert [r["vector_type"] for r in rows if not _empty(r["vx"])] == ["tangent"]


def test_scenario_4_empty_vector_type_cell_gives_a_normal() -> None:
    """Check that an empty ``vector_type`` cell on a vector row is a normal."""
    normal = _solve(_plane_table(vector_type="normal"))
    _assert_used(normal)
    np.testing.assert_array_equal(_solve(_plane_table(vector_type=None)), normal)
    np.testing.assert_array_equal(_solve(_plane_table(vector_type=NAN)), normal)


def test_scenario_5_vector_type_is_not_case_sensitive() -> None:
    """Check that ``Gradient`` and ``GRADIENT`` are gradients."""
    gradient = _solve(_plane_table(vector_type="gradient"))
    _assert_used(gradient)
    np.testing.assert_array_equal(_solve(_plane_table(vector_type="Gradient")), gradient)
    np.testing.assert_array_equal(_solve(_plane_table(vector_type="GRADIENT")), gradient)


@pytest.mark.parametrize(
    "columns",
    [["strike"], ["dip"], ["polarity"], ["strike", "dip", "polarity"]],
)
def test_scenario_6_strike_dip_polarity_columns_are_refused(columns: list[str]) -> None:
    """Check that strike, dip and polarity columns fail the load (FR-005)."""
    table = _plane_table()
    for name in columns:
        table[name] = [NAN] * len(table["X"])
    text = _load_error(table)
    assert ", ".join(columns) in text
    assert "vector_type" in text
    assert "Model.import_orientations" in text


def test_one_feature_build_of_an_dipping_plane_in_the_new_layout() -> None:
    """Check a solved build of ``an_dipping_plane`` from the imported table."""
    table = lm.Model.import_orientations(_read_case("an_dipping_plane"))
    assert "nx" not in table
    assert {"vx", "vy", "vz", "vector_type"} <= set(table)
    builder = lm.RecipeBuilder(ORIGIN, MAXIMUM, data=table)
    builder.add_foliation("strati")
    model = builder.build()
    values = np.asarray(table["val"], dtype=float)
    keep = ~np.isnan(values)
    points = np.column_stack([np.asarray(table[k], dtype=float)[keep] for k in ("X", "Y", "Z")])
    result = np.asarray(model.evaluate("strati", points))
    assert np.max(np.abs(result - values[keep])) < 5.0


# --- story 2: errors of the load ----------------------------------------------------------


def test_unknown_vector_type_names_the_row_the_value_and_the_valid_values() -> None:
    """Check the error of a ``vector_type`` that is not known (row 5, line 6)."""
    text = _load_error(_plane_table(vector_type="bedding"))
    assert "line 6" in text
    assert "vector_type" in text
    assert '"bedding"' in text
    assert "normal, gradient or tangent" in text


@pytest.mark.parametrize(
    ("vector", "given", "missing"),
    [
        ((1.0, NAN, NAN), "vx", "vy, vz"),
        ((1.0, 2.0, NAN), "vx, vy", "vz"),
        ((NAN, NAN, 1.0), "vz", "vx, vy"),
    ],
)
def test_partial_vector_names_the_row_and_the_empty_components(
    vector: tuple[float, float, float], given: str, missing: str
) -> None:
    """Check the error of a row with one or two of ``vx``, ``vy``, ``vz``."""
    text = _load_error(_plane_table(vector=vector))
    assert "line 6" in text
    assert f"the row has {given} but no {missing}" in text
    assert "give all three of vx, vy, vz" in text


def test_vector_type_with_no_vector_names_the_row() -> None:
    """Check the error of a row with a ``vector_type`` and no vector."""
    table = _plane_table(vector_type="normal")
    table["vector_type"][1] = "gradient"
    text = _load_error(table)
    assert "line 3" in text
    assert 'the row has the vector type "gradient" but no vx, vy, vz' in text


@pytest.mark.parametrize(
    "columns",
    [["nx", "ny", "nz"], ["gx", "gy", "gz"], ["tx", "ty", "tz"], ["nx", "gx", "tz"]],
)
def test_old_vector_columns_are_refused_with_the_new_names(columns: list[str]) -> None:
    """Check that the version 2 vector columns give an error (FR-007)."""
    table = _plane_table()
    for name in columns:
        table[name] = [NAN] * len(table["X"])
    text = _load_error(table)
    assert ", ".join(columns) in text
    assert "version 2 columns" in text
    assert "vx, vy, vz" in text
    assert "vector_type" in text
    assert "loop-model convert" in text


def test_old_columns_come_before_angle_columns() -> None:
    """Check that a table with both gives the error of the old columns."""
    table = _plane_table()
    table["nx"] = [NAN] * len(table["X"])
    table["strike"] = [NAN] * len(table["X"])
    assert "version 2 columns" in _load_error(table)


# --- story 4: the setters ----------------------------------------------------------------------

SETTERS = [
    ("add_normals", "normal"),
    ("add_gradients", "gradient"),
    ("add_tangents", "tangent"),
]
POSITIONS = [[100.0, 200.0, 300.0], [400.0, 500.0, 600.0]]
VECTORS = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0]]


@pytest.mark.parametrize(("method", "kind"), SETTERS)
def test_setter_adds_rows_of_its_type(method: str, kind: str) -> None:
    """Check that each setter writes its rows with its ``vector_type``."""
    builder = _builder()
    builder.add_foliation("strati")
    getattr(builder, method)("strati", POSITIONS, VECTORS)
    rows = _rows(builder.to_dict())
    assert len(rows) == 2
    for row, position, vector in zip(rows, POSITIONS, VECTORS):
        assert row["feature_name"] == "strati"
        assert [row["X"], row["Y"], row["Z"]] == position
        assert [row["vx"], row["vy"], row["vz"]] == vector
        assert row["vector_type"] == kind


def test_setter_accepts_a_handle_and_numpy_arrays_and_weights() -> None:
    """Check a feature handle, array input and the weights of a setter."""
    builder = _builder()
    handle = builder.add_foliation("strati")
    builder.add_gradients(handle, np.array(POSITIONS), np.array(VECTORS), weights=[0.5, 2.0])
    rows = _rows(builder.to_dict())
    assert [row["w"] for row in rows] == [0.5, 2.0]
    assert {row["vector_type"] for row in rows} == {"gradient"}


def test_setter_copies_its_data_at_the_call() -> None:
    """Check that a change of the array after the call has no effect."""
    builder = _builder()
    builder.add_foliation("strati")
    vectors = np.array(VECTORS)
    builder.add_normals("strati", POSITIONS, vectors)
    vectors[:] = 9.0
    assert [r["vx"] for r in _rows(builder.to_dict())] == [0.0, 1.0]


def test_setters_equal_a_table_with_vector_columns() -> None:
    """Check that the setters and a table with the same data give one recipe."""
    positions = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]]
    vectors = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]
    kinds = ["normal", "gradient", "tangent"]
    table = {
        "X": [p[0] for p in positions],
        "Y": [p[1] for p in positions],
        "Z": [p[2] for p in positions],
        "feature_name": ["strati"] * 3,
        "vx": [v[0] for v in vectors],
        "vy": [v[1] for v in vectors],
        "vz": [v[2] for v in vectors],
        "vector_type": kinds,
    }
    by_table = _builder(data=table)
    by_table.add_foliation("strati")
    by_setters = _builder()
    by_setters.add_foliation("strati")
    for (method, _), i in zip(SETTERS, range(3)):
        getattr(by_setters, method)("strati", [positions[i]], [vectors[i]])
    assert _equal(by_table.to_dict(), by_setters.to_dict())


@pytest.mark.parametrize(("method", "kind"), SETTERS)
def test_setter_with_vectors_of_two_components_names_the_call(method: str, kind: str) -> None:
    """Check the error of vectors that do not have 3 components."""
    builder = _builder()
    builder.add_foliation("strati")
    with pytest.raises(ValueError, match=rf"{method}.*'vectors'.*shape \(n, 3\)"):
        getattr(builder, method)("strati", POSITIONS, [[0.0, 1.0], [1.0, 0.0]])


@pytest.mark.parametrize(("method", "kind"), SETTERS)
def test_setter_with_positions_of_two_components_names_the_call(method: str, kind: str) -> None:
    """Check the error of positions that do not have 3 components."""
    builder = _builder()
    builder.add_foliation("strati")
    with pytest.raises(ValueError, match=rf"{method}.*'positions'.*shape \(n, 3\)"):
        getattr(builder, method)("strati", [[0.0, 1.0], [1.0, 0.0]], VECTORS)


@pytest.mark.parametrize(("method", "kind"), SETTERS)
def test_setter_with_different_row_counts_names_the_call(method: str, kind: str) -> None:
    """Check the error of a different number of positions and vectors."""
    builder = _builder()
    builder.add_foliation("strati")
    with pytest.raises(ValueError, match=rf"{method}: 'positions' has 2 rows, but 'vectors' has 1"):
        getattr(builder, method)("strati", POSITIONS, VECTORS[:1])


def test_setter_with_weights_of_wrong_shape_names_the_call() -> None:
    """Check the error of weights that do not have the shape (n,)."""
    builder = _builder()
    builder.add_foliation("strati")
    with pytest.raises(ValueError, match=r"add_normals.*'weights'"):
        builder.add_normals("strati", POSITIONS, VECTORS, weights=[1.0, 2.0, 3.0])


def test_setter_with_a_feature_that_is_not_added_names_the_call() -> None:
    """Check the error of a feature name that the builder does not know."""
    builder = _builder()
    builder.add_foliation("strati")
    with pytest.raises(ValueError, match="add_tangents: the feature 'ghost' is not added"):
        builder.add_tangents("ghost", POSITIONS, VECTORS)


@pytest.mark.parametrize("name", ["nx", "gx", "tx", "strike", "polarity"])
def test_builder_table_with_old_columns_gives_the_error_of_the_engine(name: str) -> None:
    """Check that the builder gives the same text as the load of the engine."""
    table = _plane_table()
    table[name] = [NAN] * len(table["X"])
    engine_text = _load_error(table)
    with pytest.raises(lm.DataError) as info:
        _builder(data=table)
    assert str(info.value) == engine_text
    own = {k: v for k, v in table.items() if k != "feature_name"}
    builder = _builder()
    with pytest.raises(lm.DataError):
        builder.add_foliation("strati", data=own)


# --- story 5: import and export -------------------------------------------------------------


def _angles_table() -> dict[str, list[Any]]:
    """Make a table of strike and dip rows of a feature ``strati``."""
    return {
        "X": [100.0, 400.0, 700.0],
        "Y": [100.0, 400.0, 700.0],
        "Z": [100.0, 150.0, 200.0],
        "feature_name": ["strati"] * 3,
        "val": [NAN] * 3,
        "strike": [30.0, 120.0, 250.0],
        "dip": [20.0, 45.0, 80.0],
    }


def _expected_vector(strike: float, dip: float) -> list[float]:
    """Return the unit vector of a strike and a dip in degrees."""
    s, d = math.radians(strike), math.radians(dip)
    v = [math.sin(d) * math.cos(s), -math.sin(d) * math.sin(s), math.cos(d)]
    length = math.sqrt(sum(c * c for c in v))
    return [c / length for c in v]


def test_import_gives_gradient_vectors_and_drops_the_angle_columns() -> None:
    """Check story 5, scenario 1."""
    table = lm.Model.import_orientations(_angles_table())
    assert not {"strike", "dip", "polarity"} & set(table)
    assert table["vector_type"] == ["gradient"] * 3
    for i, (s, d) in enumerate(zip([30.0, 120.0, 250.0], [20.0, 45.0, 80.0])):
        got = [table["vx"][i], table["vy"][i], table["vz"][i]]
        np.testing.assert_allclose(got, _expected_vector(s, d), atol=1e-15)


@pytest.mark.parametrize("polarity", [-1.0, 0.0])
def test_import_polarity_flips_the_vector_of_an_angle_row(polarity: float) -> None:
    """Check story 5, scenario 2 for strike and dip rows."""
    table = _angles_table()
    table["polarity"] = [1.0, polarity, NAN]
    result = lm.Model.import_orientations(table)
    assert "polarity" not in result
    plain = lm.Model.import_orientations(_angles_table())
    for key in ("vx", "vy", "vz"):
        assert result[key][0] == plain[key][0]
        assert result[key][1] == -plain[key][1]
        assert result[key][2] == plain[key][2]


def test_import_polarity_flips_the_vector_of_a_vector_row() -> None:
    """Check story 5, scenario 2 for a row that has a vector."""
    table = {
        "X": [1.0],
        "Y": [2.0],
        "Z": [3.0],
        "feature_name": ["strati"],
        "vx": [0.0],
        "vy": [0.6],
        "vz": [0.8],
        "polarity": [-1.0],
    }
    result = lm.Model.import_orientations(table)
    assert [result["vx"][0] + 0.0, result["vy"][0], result["vz"][0]] == [0.0, -0.6, -0.8]


@pytest.mark.parametrize("kind", ["normal", "gradient", "tangent"])
def test_import_uses_the_chosen_vector_type(kind: str) -> None:
    """Check story 5, scenario 3."""
    result = lm.Model.import_orientations(_angles_table(), vector_type=kind)
    assert result["vector_type"] == [kind] * 3


def test_import_with_an_unknown_vector_type_argument_is_a_value_error() -> None:
    """Check the error of a ``vector_type`` argument that is not known."""
    with pytest.raises(ValueError, match="vector_type must be normal, gradient or tangent"):
        lm.Model.import_orientations(_angles_table(), vector_type="bedding")


def test_import_of_a_row_with_a_vector_and_an_angle_names_the_row() -> None:
    """Check story 5, scenario 4 (row 2, line 3)."""
    table = _angles_table()
    table["vx"] = [NAN, 0.0, NAN]
    table["vy"] = [NAN, 0.0, NAN]
    table["vz"] = [NAN, 1.0, NAN]
    with pytest.raises(lm.DataError, match="line 3") as info:
        lm.Model.import_orientations(table)
    assert "the row has a vector and a strike and dip" in str(info.value)


def test_import_of_a_strike_with_no_dip_names_the_row() -> None:
    """Check the error of a strike with no dip."""
    table = _angles_table()
    table["dip"][0] = NAN
    with pytest.raises(lm.DataError, match="line 2") as info:
        lm.Model.import_orientations(table)
    assert "the row has strike but no dip" in str(info.value)


def test_import_of_a_polarity_that_is_not_known_names_the_value() -> None:
    """Check the error of a polarity of 2."""
    table = _angles_table()
    table["polarity"] = [1.0, 2.0, 1.0]
    with pytest.raises(lm.DataError, match="line 3") as info:
        lm.Model.import_orientations(table)
    assert "the polarity 2 is not 1, -1 or 0" in str(info.value)


def test_import_splits_a_row_with_two_vector_sets() -> None:
    """Check that two old vector sets in one row give two rows."""
    table = {
        "X": [1.0],
        "Y": [2.0],
        "Z": [3.0],
        "feature_name": ["strati"],
        "nx": [0.0],
        "ny": [0.0],
        "nz": [1.0],
        "gx": [1.0],
        "gy": [0.0],
        "gz": [0.0],
    }
    result = lm.Model.import_orientations(table)
    assert result["vector_type"] == ["normal", "gradient"]
    assert result["X"] == [1.0, 1.0]
    assert [result["vx"], result["vz"]] == [[0.0, 1.0], [1.0, 0.0]]


def test_import_is_a_static_method_of_the_builder_with_the_same_result() -> None:
    """Check that ``RecipeBuilder.import_orientations`` equals the ``Model`` one."""
    for kind in ("gradient", "normal"):
        got = lm.RecipeBuilder.import_orientations(_angles_table(), vector_type=kind)
        want = lm.Model.import_orientations(_angles_table(), vector_type=kind)
        assert _equal(got, want)


def _model_of(table: dict[str, list[Any]]) -> Any:
    """Make a model of one foliation with an imported table (no solve)."""
    return lm.Model.from_dict(_recipe(table))


def test_export_gives_strike_and_dip_of_normal_and_gradient_rows() -> None:
    """Check story 5, scenario 5 and the model path of scenario 6."""
    table = lm.Model.import_orientations(_angles_table(), vector_type="normal")
    out = _model_of(table).export_orientations()
    np.testing.assert_allclose(out["strike"], _angles_table()["strike"], atol=1e-9)
    np.testing.assert_allclose(out["dip"], _angles_table()["dip"], atol=1e-9)


def test_export_of_a_feature_and_of_both_targets() -> None:
    """Check the ``feature`` argument and the error of two targets.

    The ``feature`` argument exports the own table of the feature (plan OP5),
    so the table goes into the ``data_source`` of the feature ``strati``.
    """
    recipe = _recipe(lm.Model.import_orientations(_angles_table()))
    source = recipe["model"].pop("data_source")
    for feature in recipe["model"]["features"]:
        if feature["name"] == "strati":
            feature["data_source"] = source
    model = lm.Model.from_dict(recipe)
    assert len(model.export_orientations(feature="strati")["strike"]) == 3
    with pytest.raises(ValueError):
        model.export_orientations(feature="strati", unit="a")


def test_export_of_a_tangent_row_has_empty_angles_and_warns() -> None:
    """Check that a tangent row gives empty angles and a ``UserWarning``."""
    table = lm.Model.import_orientations(_angles_table())
    table["vector_type"][1] = "tangent"
    model = _model_of(table)
    with pytest.warns(UserWarning, match="1 tangent rows have no strike and dip"):
        out = model.export_orientations()
    assert _empty(out["strike"][1]) and _empty(out["dip"][1])
    assert not _empty(out["strike"][0]) and not _empty(out["dip"][2])


def test_export_with_the_builder_path() -> None:
    """Check the import and the export of a table that goes through a builder."""
    table = lm.RecipeBuilder.import_orientations(_angles_table())
    builder = _builder(data=table)
    builder.add_foliation("strati")
    model = lm.Model.from_dict(builder.to_dict())
    out = model.export_orientations()
    np.testing.assert_allclose(out["strike"], _angles_table()["strike"], atol=1e-9)
    np.testing.assert_allclose(out["dip"], _angles_table()["dip"], atol=1e-9)


def test_export_of_a_model_with_no_table_is_a_recipe_error() -> None:
    """Check the error of an export when the model has no table."""
    builder = _builder()
    builder.add_foliation("strati")
    model = lm.Model.from_dict(builder.to_dict())
    with pytest.raises(lm.RecipeError, match="the model has no data table"):
        model.export_orientations()


# --- SC-005: the setters equal the table -------------------------------------------------------


def _has_vector(table: dict[str, list[Any]], i: int) -> bool:
    """Check that row ``i`` of a table has a vector."""
    return not all(_empty(table[k][i]) for k in ("vx", "vy", "vz"))


@pytest.mark.parametrize("case", CASE_NAMES)
def test_sc005_setters_equal_table(case: str) -> None:
    """Check that the setters and the full table give one recipe (SC-005).

    The table of (a) holds all rows, the vector rows last in (feature, type)
    order. The builder (b) has the rows with no vector and one setter call for
    each (feature, type). On a vector row the cells of all columns that a
    setter does not write are emptied in both builders, as a setter has no
    such cells.
    """
    table = lm.Model.import_orientations(_read_case(case))
    count = len(table["X"])
    names = list(dict.fromkeys(table["feature_name"]))
    plain = [i for i in range(count) if not _has_vector(table, i)]
    plain_set = set(plain)
    vector = [i for i in range(count) if _has_vector(table, i)]
    vector.sort(
        key=lambda i: (names.index(table["feature_name"][i]), TYPE_ORDER[table["vector_type"][i]])
    )
    columns = list(table)

    def pick(order: list[int]) -> dict[str, list[Any]]:
        """Return the rows of ``order`` as a table."""
        out = {}
        for name in columns:
            keep = name in SETTER_COLUMNS
            out[name] = [table[name][i] if (i in plain_set or keep) else NAN for i in order]
        return out

    full = _builder(data=pick(plain + vector))
    parts = _builder(data=pick(plain))
    for name in names:
        full.add_foliation(name)
        parts.add_foliation(name)
    groups: dict[tuple[str, str], list[int]] = {}
    for i in vector:
        groups.setdefault((table["feature_name"][i], table["vector_type"][i]), []).append(i)
    setters = {"normal": "add_normals", "gradient": "add_gradients", "tangent": "add_tangents"}
    for (name, kind), rows in groups.items():
        positions = np.array([[table[k][i] for k in ("X", "Y", "Z")] for i in rows])
        vectors = np.array([[table[k][i] for k in ("vx", "vy", "vz")] for i in rows])
        kwargs: dict[str, Any] = {}
        if "w" in table:
            kwargs["weights"] = np.array([table["w"][i] for i in rows], dtype=float)
        getattr(parts, setters[kind])(name, positions, vectors, **kwargs)
    assert _equal(full.to_dict(), parts.to_dict())


def test_the_sc005_cases_are_the_36_golden_cases() -> None:
    """Check that the parametrised cases are the 36 golden cases."""
    assert len(CASE_NAMES) == 36
    assert copy.copy(CASE_NAMES) == sorted(CASE_NAMES)
