"""Check the Python instruction references of the faulted fault cases."""

from __future__ import annotations

import importlib.util
import json
from pathlib import Path

import numpy as np

SCRIPT = Path(__file__).resolve().parent / "make_faulted_fault_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_faulted_fault_fixtures", SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fixtures)

#: The faulted fault -> the names of its ``order``.
ORDERS = {"fault_1": ["fault_0"], "fault_a": ["fault_b"]}
#: The size (cols) of each family of a data table.
COLS = {"value": 5, "gradient": 7, "normal": 7, "tangent": 7}


def _paths() -> list:
    """Return the paths of all fault files of the cases and of ``zero_b``.

    Returns
    -------
    list of pathlib.Path
        The paths.
    """
    paths = [fixtures.OUT / case / f"{f}.json" for case, f in _faults()]
    paths += [
        fixtures.OUT / fixtures.ZERO_CASE / fixtures.ZERO_FOLDER / f"{f}.json"
        for f in fixtures.CASES[fixtures.ZERO_CASE]
    ]
    return paths


def _faults() -> list:
    """Return the pairs (case, faulted fault).

    Returns
    -------
    list of tuple
        The pairs.
    """
    return [(case, fault) for case, faults in fixtures.CASES.items() for fault in faults]


def _check_table(table: dict, cols: int, where: str) -> None:
    """Check that a table has its column count and a whole number of rows.

    Parameters
    ----------
    table : dict
        The table with ``cols`` and ``values``.
    cols : int
        The expected column count.
    where : str
        Name of the table, for the error message.
    """
    assert set(table) == {"cols", "values"}, where
    assert table["cols"] == cols and len(table["values"]) % cols == 0, where


def _check_file(path: Path) -> None:
    """Check the keys and the sizes of one fault file.

    Parameters
    ----------
    path : pathlib.Path
        The JSON file.
    """
    name = str(path)
    content = json.loads(path.read_text())
    assert set(content) == fixtures.KEYS, name
    assert content["jobs_from"] in ("native", "builder"), name
    assert set(content["geometry"]) == {
        "center",
        "normal",
        "slip",
        "strike",
        "major_axis",
        "minor_axis",
        "intermediate_axis",
    }, name
    for key in ("support", "support_unfaulted"):
        support = content[key]
        assert set(support) == {"origin", "step", "nsteps"}, name
        assert all(len(support[k]) == 3 for k in support), name
    assert len(content["jobs"]) == 3 and len(content["restored"]) == 3, name
    for coordinate, job in enumerate(content["jobs"]):
        assert job["coordinate"] == coordinate, name
        assert {"data", "orthogonal", "faults", "vector_faults"} <= set(job), name
        for family, table in job["data"].items():
            assert table["cols"] > 0, name
            _check_table(table, table["cols"], f"{name} {family}")
        assert sum(len(t["values"]) for t in job["data"].values()) > 0, name
        for entry in job["orthogonal"]:
            assert set(entry) == {"reference", "points", "weight", "scale"}, name
            assert all(len(point) == 3 for point in entry["points"]), name
        restored = content["restored"][coordinate]
        assert set(restored) == set(COLS), name
        for family, cols in COLS.items():
            _check_table(restored[family], cols, f"{name} restored {family}")
    assert any(job["orthogonal"] for job in content["jobs"]), name
    assert all(isinstance(n, str) for n in content["order"]), name


def test_each_case_has_its_recipes_and_files() -> None:
    """Each case has ``recipe.yaml``, ``recipe.v3.yaml`` and one file for each faulted fault."""
    for case, fault in _faults():
        folder = fixtures.OUT / case
        assert (folder / "recipe.yaml").is_file(), case
        assert (folder / "recipe.v3.yaml").is_file(), case
        assert (folder / f"{fault}.json").is_file(), case
    zero = fixtures.OUT / fixtures.ZERO_CASE / fixtures.ZERO_FOLDER
    for fault in fixtures.CASES[fixtures.ZERO_CASE]:
        assert (zero / f"{fault}.json").is_file()


def test_the_files_have_the_keys_and_sizes() -> None:
    """Each fault file has the keys and the sizes of the format."""
    for path in _paths():
        _check_file(path)


def test_the_order_is_the_chain_of_cutting_faults() -> None:
    """``order`` of ``fault_1`` is ``["fault_0"]`` and of ``fault_a`` is ``["fault_b"]``."""
    for case, fault in _faults():
        content = json.loads((fixtures.OUT / case / f"{fault}.json").read_text())
        assert content["order"] == ORDERS[fault], fault


def test_the_fields_files_hold_the_displacing_faults() -> None:
    """``faults.fields.npz`` has the 3 fields of each displacing fault and no other field."""
    for case, faults in fixtures.DISPLACING.items():
        path = fixtures.OUT / case / "faults.fields.npz"
        digest = fixtures.recipe_digest(
            fixtures.read_recipe_file(fixtures.OUT / case / "recipe.v3.yaml")
        )
        with np.load(path) as archive:
            metadata = json.loads(str(archive["__metadata__"]))
            names = {f"{fault}__{c}" for fault in faults for c in range(3)}
            assert set(archive.files) == names | {"__metadata__"}, case
            assert set(metadata["fields"]) == names, case
            assert metadata["recipe_sha256"] == digest, case
            for name in names:
                assert archive[name].shape == (metadata["fields"][name]["dof"],), name


def test_the_references_have_ids_and_displacements() -> None:
    """``reference.npz`` has the arrays of the same size, some finite ids and some throw."""
    for case, faults in fixtures.CASES.items():
        names = fixtures.DISPLACING[case] + faults
        with np.load(fixtures.OUT / case / "reference.npz") as archive:
            assert set(archive.files) == {
                "model_points",
                "ids",
                *(f"displacement::{f}" for f in names),
            }, case
            points, ids = archive["model_points"], archive["ids"]
            assert points.shape == (int(np.prod(fixtures.REFERENCE_CELLS)), 3), case
            assert ids.shape == points.shape[:1], case
            assert np.isfinite(ids).any(), case
            for fault in names:
                displacement = archive[f"displacement::{fault}"]
                assert displacement.shape == ids.shape, fault
                assert np.any(np.nan_to_num(displacement) != 0.0), fault
