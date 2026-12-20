"""Check the Python instruction references of the mesh fault cases."""

from __future__ import annotations

import importlib.util
import json
import math
from pathlib import Path

import numpy as np

SCRIPT = Path(__file__).resolve().parent / "make_mesh_fault_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_mesh_fault_fixtures", SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fixtures)

KEYS = {"feature", "method", "geometry", "support", "barycentres", "jobs", "order", "sample_rule"}
SUPPORT_KEYS = {"origin", "step", "cells", "n_nodes", "n_elements", "nodes"}
JOB_KEYS = {"coordinate", "value", "gradient", "normal", "tangent", "orthogonal"}


def _compare(new: object, old: object, where: str) -> None:
    """Compare a new item with the item of the file.

    Parameters
    ----------
    new : object
        Item that the script makes now.
    old : object
        Item read from the JSON file.
    where : str
        Path of the item, for the error message.
    """
    if isinstance(new, dict):
        assert isinstance(old, dict) and set(new) == set(old), where
        for key, value in new.items():
            _compare(value, old[key], f"{where}.{key}")
    elif isinstance(new, list):
        assert isinstance(old, list) and len(new) == len(old), where
        for i, value in enumerate(new):
            _compare(value, old[i], f"{where}[{i}]")
    elif isinstance(new, float):
        assert isinstance(old, (int, float)), where
        assert math.isclose(new, old, rel_tol=1e-12, abs_tol=1e-12), where
    else:
        assert new == old, where


def _check_file(path: Path) -> None:
    """Check the keys and the sizes of one fault file.

    Parameters
    ----------
    path : pathlib.Path
        The JSON file.
    """
    content = json.loads(path.read_text())
    assert set(content) == KEYS, path.name
    assert content["order"] == fixtures.ORDER[content["method"]], path.name
    support = content["support"]
    assert set(support) == SUPPORT_KEYS, path.name
    assert len(support["nodes"]) == 3 and all(len(n) == 3 for n in support["nodes"]), path.name
    assert len(support["cells"]) == 3 and support["n_elements"] > 0, path.name
    assert len(content["barycentres"]) == 10, path.name
    assert len(content["jobs"]) == 3, path.name
    for coordinate, job in enumerate(content["jobs"]):
        assert set(job) == JOB_KEYS and job["coordinate"] == coordinate, path.name
        for family in ("value", "gradient", "normal", "tangent"):
            table = job[family]
            assert len(table["values"]) == table["cols"] * (len(table["values"]) // table["cols"])
        for entry in job["orthogonal"]:
            assert set(entry) == {"reference", "points", "weight"}, path.name
            assert all(len(point) == 3 for point in entry["points"]), path.name
    assert any(job["orthogonal"] for job in content["jobs"]), path.name
    if content["sample_rule"] == "gauss4":
        points = content["jobs"][1]["orthogonal"][0]["points"]
        assert len(points) % 4 == 0, path.name


def test_there_is_one_file_for_each_fault_and_method() -> None:
    """Each case and method has its files, or a ``.failed.json`` file (SC-001, SC-012)."""
    names = {p.name for p in fixtures.OUT.iterdir()}
    for case in fixtures.MESH_CASES:
        for method in fixtures.METHODS:
            failed = f"{case}__{method}.failed.json" in names
            for fault in fixtures.fixtures.FAULT_CASES[case]:
                assert failed or f"{case}__{fault}__{method}.json" in names
    for method in fixtures.METHODS:
        name = f"an_fault_throw__fault__{method}_gauss4.json"
        assert name in names or f"an_fault_throw__{method}_gauss4.failed.json" in names


def test_the_files_have_the_keys_and_sizes() -> None:
    """Each fault file has the keys and the sizes of the format."""
    paths = [p for p in fixtures.OUT.glob("*.json") if not p.name.endswith(".failed.json")]
    assert len(paths) >= 1
    for path in paths:
        _check_file(path)


def test_a_new_build_gives_the_same_numbers() -> None:
    """A new run of ``an_fault_throw`` with PLI gives the numbers of the file."""
    _model, contents = fixtures.build_case("an_fault_throw", "PLI")
    old = json.loads((fixtures.OUT / "an_fault_throw__fault__PLI.json").read_text())
    _compare(contents["fault"], old, "an_fault_throw__fault__PLI")


def test_there_is_one_npz_for_each_case_and_method() -> None:
    """Each case and method has its ``.npz`` file or a ``.failed.json`` file (SC-002)."""
    names = {p.name for p in fixtures.OUT.iterdir()}
    for case in fixtures.MESH_CASES:
        for method in fixtures.METHODS:
            assert (
                f"{case}__{method}.npz" in names or f"{case}__{method}.failed.json" in names
            ), f"{case} {method}"


def test_the_npz_files_have_the_arrays_and_sizes() -> None:
    """The arrays of each ``.npz`` file exist, their sizes agree and some values are finite."""
    n_points = int(np.prod(fixtures.GRID))
    for path in fixtures.OUT.glob("*.npz"):
        case = path.name.split("__")[0]
        with np.load(path) as data:
            expected = {"model_points"}
            assert data["model_points"].shape == (n_points, 3), path.name
            for fault in fixtures.fixtures.FAULT_CASES[case]:
                expected |= {f"points::{fault}", f"displacement::{fault}"}
                expected |= {f"frame::{fault}::{c}" for c in range(3)}
                expected |= {f"iterations::{fault}::{c}" for c in range(3)} | {f"nodes::{fault}"}
                for c in range(3):
                    iterations = int(data[f"iterations::{fault}::{c}"])
                    assert iterations <= 10 * int(data[f"nodes::{fault}"]), f"{path.name} {c}"
                assert data[f"points::{fault}"].shape == (n_points, 3), path.name
                assert data[f"displacement::{fault}"].shape == (n_points,), path.name
                finite = 0
                for c in range(3):
                    frame = data[f"frame::{fault}::{c}"]
                    assert frame.shape == (n_points,), path.name
                    finite += int(np.isfinite(frame).sum())
                assert finite > 0, path.name
            if case in fixtures.IDS_CASES:
                expected.add("ids")
                assert data["ids"].shape == (n_points,), path.name
            assert set(data.files) == expected, path.name
