"""Test the engine model object `loop_model_core.Model` (stories 1, 3, 4, 6 and 7)."""

from __future__ import annotations

import copy
import pickle
import shutil
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import pytest

from tests.native.engine_fixtures import cli_binary, v3_recipe  # noqa: F401

# The tests need the engine package; without it they skip (SC-010).
lm = pytest.importorskip("loop_model_core")

THROW = "an_fault_throw"
UNCONFORMITIES = "ex_basic_6_unconformities_and_faults"
MAP_FAULTS = "ex_advanced_1_map_with_faults"


def _points(model: lm.Model, count: int, seed: int = 0) -> np.ndarray:
    """Make points inside the bounding box of a model.

    Parameters
    ----------
    model : loop_model_core.Model
        The model.
    count : int
        The number of points.
    seed : int
        The seed of the random generator.

    Returns
    -------
    numpy.ndarray, shape (count, 3)
        Points that are at least 1 percent of the box inside the box.
    """
    box = model.recipe["model"]["bounding_box"]
    low = np.array(box["origin"], dtype=float)
    size = np.array(box["maximum"], dtype=float) - low
    unit = np.random.default_rng(seed).random((count, 3))
    return low + size * (0.01 + 0.98 * unit)


def _fault_names(model: lm.Model) -> list:
    """Return the names of the fault features of a model."""
    return [f["name"] for f in model.recipe["model"]["features"] if f["kind"] == "fault"]


def _fast_recipe(v3_recipe, tmp_path: Path, case: str) -> Path:  # noqa: F811
    """Copy a recipe with its data and make each interpolation grid small.

    Parameters
    ----------
    v3_recipe : callable
        The fixture that converts a golden case.
    tmp_path : pathlib.Path
        The folder for the copy.
    case : str
        The name of the golden case.

    Returns
    -------
    pathlib.Path
        The recipe copy. A build of it is about 15 times faster than a build of the case.
    """
    source = v3_recipe(case)
    folder = tmp_path / "fast"
    shutil.copytree(source.parent, folder)
    target = folder / source.name
    target.write_text(target.read_text().replace("nelements: 10000.0", "nelements: 1500.0"))
    return target


@pytest.fixture(scope="module")
def throw_model(v3_recipe) -> lm.Model:  # noqa: F811
    """Give the built model of `an_fault_throw`. Tests only read it."""
    model = lm.Model.from_file(v3_recipe(THROW))
    model.update()
    return model


def _rust(binary: Path, recipe: Path, points: Path, out: Path, what: str) -> np.ndarray:
    """Run `loop-model evaluate` with one thread and read the `.npy` result."""
    subprocess.run(
        [
            str(binary),
            "evaluate",
            str(recipe),
            "--points",
            str(points),
            "--out",
            str(out),
            "--what",
            what,
            "--threads",
            "1",
        ],
        check=True,
        capture_output=True,
    )
    return np.load(out)


@pytest.mark.parametrize("case", [THROW, UNCONFORMITIES, MAP_FAULTS])
def test_sc001_object_equals_rust_bit_for_bit(case, cli_binary, v3_recipe, tmp_path):  # noqa: F811
    recipe = v3_recipe(case)
    model = lm.Model.from_file(recipe, threads=1)
    built = model.update()["built"]
    faults = _fault_names(model)
    foliations = [name for name in built if name not in faults]
    assert foliations and faults
    points = _points(model, 1000)
    points_file = tmp_path / "points.npy"
    np.save(points_file, points)

    expected = {}
    for name in foliations:
        expected[f"value:{name}"] = model.evaluate(name, points)
        expected[f"gradient:{name}"] = model.gradients(name, points)
    expected["ids"] = model.unit_ids(points)
    expected["displacement"] = model.displacement(points)
    expected[f"displacement:{faults[0]}"] = model.displacement(points, faults[0])

    # Each Rust run builds the model again with one thread. Run some at the same time.
    def run(item):
        index, what = item
        return what, _rust(cli_binary, recipe, points_file, tmp_path / f"{index}.npy", what)

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(run, enumerate(expected)))
    for what, rust in results:
        assert rust.shape == expected[what].shape, what
        assert np.array_equal(expected[what], rust, equal_nan=True), what


def test_sc005_a_second_thread_runs_during_an_update(v3_recipe):  # noqa: F811
    model = lm.Model.from_file(v3_recipe(MAP_FAULTS), threads=1)
    box = model.recipe["model"]["bounding_box"]
    nsteps = [2 * n for n in box["nsteps"]]
    model.edit("bounding_box", origin=box["origin"], maximum=box["maximum"], nsteps=nsteps)
    done = threading.Event()
    steps = []

    def stepper():
        count = 0
        while not done.is_set():
            time.sleep(0.001)
            count += 1
        steps.append(count)

    thread = threading.Thread(target=stepper)
    thread.start()
    start = time.perf_counter()
    try:
        model.update()
    finally:
        seconds = time.perf_counter() - start
        done.set()
        thread.join()
    # SC-005 needs an update of at least 1 s. It takes about 4.6 s here, so a fast machine
    # still passes. With the Python lock held, the second thread would make almost no steps.
    assert seconds >= 1.0, f"the update took {seconds:.2f} s; it must take at least 1 s"
    assert steps[0] >= 100


def test_sc006_save_and_load_give_no_solve(v3_recipe, tmp_path):  # noqa: F811
    model = lm.Model.from_file(v3_recipe(THROW))
    model.update()
    points = _points(model, 200)
    target = tmp_path / "saved.yaml"
    model.save(target)

    loaded = lm.Model.from_file(target)
    assert loaded.stale == []
    assert loaded.update()["built"] == []
    assert np.array_equal(
        model.evaluate("strati", points), loaded.evaluate("strati", points), equal_nan=True
    )
    assert np.array_equal(model.unit_ids(points), loaded.unit_ids(points))


def test_sc011_cancel_keeps_the_edits(v3_recipe, tmp_path):  # noqa: F811
    model = lm.Model.from_file(_fast_recipe(v3_recipe, tmp_path, UNCONFORMITIES), threads=1)
    model.update()
    points = _points(model, 200)
    before = model.evaluate("strati", points)
    # A new grid makes all features stale: the cancel comes after the first solve.
    box = model.recipe["model"]["bounding_box"]
    nsteps = [n + 3 for n in box["nsteps"]]
    model.edit("bounding_box", origin=box["origin"], maximum=box["maximum"], nsteps=nsteps)
    stale = model.stale
    assert len(stale) >= 5
    events = []
    after_cancel = []

    def progress(event):
        events.append((event["stage"], event["feature"], event["index"]))
        if after_cancel or any(stage == "end" for stage, _, _ in events[:-1]):
            after_cancel.append(events[-1])
        elif event["stage"] == "end":
            model.cancel()

    with pytest.raises(lm.CancelledError):
        model.update(progress)
    # The cancel stops the update after the first solve: no other solve starts.
    assert [stage for stage, _, _ in events] == ["start", "end"]
    assert after_cancel == []
    assert model.stale == stale
    assert model.recipe["model"]["bounding_box"]["nsteps"] == nsteps
    assert np.array_equal(model.evaluate("strati", points), before, equal_nan=True)
    assert model.progress()["running"] is False

    report = model.update()
    assert report["built"] == stale
    assert model.stale == []


def test_spec037_a_raise_in_progress_stops_the_last_solve(v3_recipe, tmp_path):  # noqa: F811
    model = lm.Model.from_file(_fast_recipe(v3_recipe, tmp_path, UNCONFORMITIES), threads=1)
    events = []
    model.update(lambda event: events.append((event["stage"], event["index"])))
    last = max(index for _, index in events)

    def raise_at(stage):
        def progress(event):
            if (event["stage"], event["index"]) == (stage, last):
                raise KeyError("on purpose")

        return progress

    def make_all_stale():
        box = model.recipe["model"]["bounding_box"]
        nsteps = [n + 1 for n in box["nsteps"]]
        model.edit("bounding_box", origin=box["origin"], maximum=box["maximum"], nsteps=nsteps)
        return model.stale

    # At the start of the last solve, that solve stops. The model keeps the edit.
    stale = make_all_stale()
    with pytest.raises(KeyError, match="on purpose"):
        model.update(raise_at("start"))
    assert model.stale == stale

    # At the end of the last solve, no work is left. The update is complete.
    report = model.update(raise_at("end"))
    assert report["built"] == stale
    assert any("at the end of the last solve" in text for text in report["warnings"])
    assert model.stale == []


def test_sc013_read_access_changes_nothing(v3_recipe, tmp_path):  # noqa: F811
    model = lm.Model.from_file(_fast_recipe(v3_recipe, tmp_path, UNCONFORMITIES), threads=1)
    model.update()
    model.edit("fault_displacement", fault="fault", value=50.0)
    names = ["fault", "strati"]
    points = _points(model, 50)
    groups = [h["group"]["name"] for h in model.history if "group" in h]
    assert "strati" in groups

    def state():
        return model.stale, [model.revision(name) for name in names], model.recipe, model.history

    reads = [
        lambda: model.recipe,
        lambda: model.history,
        lambda: model.stale,
        lambda: model.progress(),
        lambda: [model.revision(name) for name in names],
        lambda: model.boundary_values(groups[0]),
        lambda: model.evaluate("strati", points),
        lambda: model.gradients("strati", points),
        lambda: model.unit_ids(points),
        lambda: model.displacement(points),
        lambda: model.displacement(points, "fault"),
        lambda: model.isosurfaces("strati"),
        lambda: model.stratigraphic_surfaces(),
        lambda: model.fault_surfaces(),
        lambda: model.block_model(features=["strati"], displacement=True),
    ]
    before = state()
    assert "strati" in before[0]
    for read in reads:
        read()  # each read works on a stale model
        assert state() == before
    assert model.recipe is not model.recipe


def test_sc017_exports():
    assert lm.ENGINE_VERSION == 1
    assert lm.RECIPE_VERSION == 3
    assert not hasattr(lm, "NativeModel")
    assert not hasattr(lm, "NATIVE_MODEL_VERSION")


@pytest.mark.parametrize("make", [copy.copy, copy.deepcopy, pickle.dumps])
def test_sc018_copy_and_pickle_give_a_type_error(make, throw_model):
    with pytest.raises(TypeError, match="save"):
        make(throw_model)


def test_story1_all_ways_to_make_a_model_agree(v3_recipe):  # noqa: F811
    path = v3_recipe(THROW)
    from_file = lm.Model.from_file(path)
    from_text = lm.Model.from_text(path.read_text(), base=path.parent)
    from_dict = lm.Model.from_dict(from_file.recipe, base=path.parent)
    assert from_text.recipe == from_file.recipe
    assert from_dict.recipe == from_file.recipe
    assert from_text.stale == from_dict.stale == from_file.stale == ["fault", "strati"]
    points = _points(from_file, 100)
    from_file.update()
    from_text.update()
    from_dict.update()
    expected = from_file.evaluate("strati", points)
    assert np.array_equal(expected, from_text.evaluate("strati", points), equal_nan=True)
    assert np.array_equal(expected, from_dict.evaluate("strati", points), equal_nan=True)
    with pytest.raises(ValueError):
        lm.Model.from_text("{}", format="toml")
    with pytest.raises(TypeError):
        lm.Model()


def test_story1_points_edge_cases(throw_model):
    empty = throw_model.evaluate("strati", np.zeros((0, 3)))
    assert empty.shape == (0,)
    assert throw_model.gradients("strati", np.zeros((0, 3))).shape == (0, 3)
    assert throw_model.unit_ids(np.zeros((0, 3))).shape == (0,)
    points = np.array([[100, 200, 100], [300, 400, 250], [900, 800, 400]])
    as_float = throw_model.evaluate("strati", points.astype(float))
    assert np.array_equal(throw_model.evaluate("strati", points), as_float, equal_nan=True)
    assert np.array_equal(throw_model.evaluate("strati", points.tolist()), as_float, equal_nan=True)
    with pytest.raises(ValueError, match="shape"):
        throw_model.evaluate("strati", np.zeros((4, 2)))


def _check_surface(surface: dict) -> None:
    """Check the arrays and the keys of one surface of plan D3."""
    assert set(surface) == {"name", "vertices", "triangles", "data", "association", "value_maps"}
    vertices, triangles = surface["vertices"], surface["triangles"]
    assert vertices.dtype == np.float64 and vertices.ndim == 2 and vertices.shape[1] == 3
    assert triangles.dtype == np.uint32 and triangles.ndim == 2 and triangles.shape[1] == 3
    assert triangles.max() < len(vertices)
    assert set(surface["association"]) == set(surface["data"])
    assert set(surface["association"].values()) <= {"vertex", "cell", "object"}
    assert isinstance(surface["value_maps"], dict)
    for name, kind in surface["association"].items():
        if kind == "vertex":
            assert len(surface["data"][name]) == len(vertices), name
        elif kind == "cell":
            assert len(surface["data"][name]) == len(triangles), name


def _file_stems(names):
    """Give the file stem of each surface name, as the command `build` does.

    Parameters
    ----------
    names : list of str
        The surface names, in the order of writing (stratigraphic, then fault).

    Returns
    -------
    list of str
        The stem of each name: a letter, a digit, `-` and `_` stay, all else becomes `_`.
        A stem that is already used gets `_<index>` (the index in its own list).
    """
    used = set()
    stems = []
    for index, name in enumerate(names):
        base = "".join(c if (c.isascii() and c.isalnum()) or c in "-_" else "_" for c in name)
        stem, extra = base, index
        while stem in used:
            stem = f"{base}_{extra}"
            extra += 1
        used.add(stem)
        stems.append(stem)
    return stems


def test_story4_surfaces_and_block_model_equal_the_rust_files(
    cli_binary,  # noqa: F811
    v3_recipe,  # noqa: F811
    tmp_path,
):
    vtk = pytest.importorskip("vtk")
    from vtk.util.numpy_support import vtk_to_numpy

    recipe = v3_recipe(THROW)
    out = tmp_path / "out"
    subprocess.run(
        [
            str(cli_binary),
            "build",
            str(recipe),
            "--out",
            str(out),
            "--surfaces",
            "--block-model",
            "--cells",
            "6",
            "6",
            "4",
            "--threads",
            "1",
        ],
        check=True,
        capture_output=True,
    )

    model = lm.Model.from_file(recipe, threads=1)
    model.update()
    strati = model.stratigraphic_surfaces()["surfaces"]
    faults = model.fault_surfaces()["surfaces"]
    block = model.block_model(cells=(6, 6, 4))
    surfaces = strati + faults
    stems = _file_stems([surface["name"] for surface in surfaces])
    assert surfaces
    files = sorted(p.name for p in (out / "surfaces").glob("*.vtp"))
    assert files == sorted(f"{stem}.vtp" for stem in stems)

    side = float(np.max(np.asarray(block["cell_sizes"]) * np.asarray(block["cells"])))
    tol = 1e-9 * side
    for surface, stem in zip(surfaces, stems):
        path = out / "surfaces" / f"{stem}.vtp"
        assert path.exists(), f"no file for the surface {surface['name']}"
        reader = vtk.vtkXMLPolyDataReader()
        reader.SetFileName(str(path))
        reader.Update()
        poly = reader.GetOutput()
        vertices = vtk_to_numpy(poly.GetPoints().GetData())
        triangles = vtk_to_numpy(poly.GetPolys().GetConnectivityArray()).reshape(-1, 3)
        np.testing.assert_allclose(vertices, surface["vertices"], rtol=0, atol=tol)
        np.testing.assert_array_equal(triangles, surface["triangles"])

    reader = vtk.vtkXMLImageDataReader()
    reader.SetFileName(str(out / "block_model.vti"))
    reader.Update()
    image = reader.GetOutput()
    np.testing.assert_array_equal(np.array(image.GetDimensions()) - 1, block["cells"])
    np.testing.assert_allclose(image.GetOrigin(), block["origin"], rtol=0, atol=tol)
    np.testing.assert_allclose(image.GetSpacing(), block["cell_sizes"], rtol=0, atol=tol)
    cell_data = image.GetCellData()
    compared = 0
    for name, values in block["data"].items():
        values = np.asarray(values)
        # The VTK writer writes no text array and no object array.
        if values.dtype.kind in "USO" or block["association"].get(name) == "object":
            continue
        compared += 1
        array = cell_data.GetArray(name)
        assert array is not None, f"no array {name} in block_model.vti"
        read = vtk_to_numpy(array)
        if np.issubdtype(values.dtype, np.floating):
            np.testing.assert_allclose(read, values, rtol=0, atol=1e-9, equal_nan=True)
        else:
            np.testing.assert_array_equal(read, values)
    assert compared and "unit_id" in block["data"]


def test_story4_surfaces_and_block_model(throw_model):
    for result in (throw_model.isosurfaces("strati"), throw_model.fault_surfaces()):
        assert set(result) == {"surfaces", "skipped", "stale"}
        assert result["surfaces"]
        assert result["stale"] == []
        for surface in result["surfaces"]:
            _check_surface(surface)
    assert set(throw_model.stratigraphic_surfaces()) == {"surfaces", "skipped", "stale"}

    block = throw_model.block_model(cells=(5, 4, 3), features=["strati"], displacement=True)
    assert set(block) == {
        "name",
        "origin",
        "cell_sizes",
        "cells",
        "frame_origin",
        "rotation",
        "data",
        "association",
        "value_maps",
        "skipped",
        "stale",
    }
    assert block["cells"] == [5, 4, 3]
    assert len(block["origin"]) == 3 and len(block["cell_sizes"]) == 3
    assert block["frame_origin"] is None and block["rotation"] is None
    assert {"unit_id", "strati", "displacement"} <= set(block["data"])
    assert set(block["association"]) == set(block["data"])
    for name in ("unit_id", "strati", "displacement"):
        assert block["data"][name].shape == (60,), name
    assert block["data"]["unit_id"].dtype == np.int64
    assert block["data"]["strati"].dtype == np.float64


def test_story6_progress_returns_at_once_during_an_update(v3_recipe):  # noqa: F811
    model = lm.Model.from_file(v3_recipe(MAP_FAULTS), threads=1)
    assert model.progress() == {"running": False, "feature": None, "started": 0, "finished": 0}
    worker = threading.Thread(target=model.update)
    worker.start()
    longest = 0.0
    seen = []
    deadline = time.perf_counter() + 120
    while time.perf_counter() < deadline:
        start = time.perf_counter()
        state = model.progress()
        longest = max(longest, time.perf_counter() - start)
        seen.append(state)
        if not state["running"] and state["finished"] > 0:
            break
        time.sleep(0.01)
    worker.join()
    assert any(state["running"] for state in seen)
    assert longest < 0.1
    final = model.progress()
    assert final["running"] is False
    assert final["finished"] == final["started"] > 0
    assert model.stale == []
