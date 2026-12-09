"""Check the foliation build against Python: the reference jobs and the saved models."""

from __future__ import annotations

import importlib.util
import json
import math
import shutil
import subprocess
from pathlib import Path

import numpy as np
import pytest
import yaml

from LoopStructural.modelling.core._recipe_io import read_recipe_file, recipe_digest

for _package in ("loop_common_core", "loop_interpolation_core", "loop_model_core"):
    pytest.importorskip(_package)

SCRIPT = Path(__file__).resolve().parent / "make_instruction_fixtures.py"
_spec = importlib.util.spec_from_file_location("make_instruction_fixtures", SCRIPT)
fixtures = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fixtures)


def _compare(new: object, old: object, where: str) -> None:
    """Compare a new fixture item with the item of the file.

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


def test_there_is_one_file_for_each_name() -> None:
    """The folder has the file of each name.

    The folder can also have files that another script writes.
    """
    assert len(fixtures.CASES) == 6
    assert {f"{name}.json" for name in fixtures.NAMES} <= {p.name for p in fixtures.OUT.iterdir()}


def test_there_is_one_file_for_each_fault() -> None:
    """Each fault of the 14 cases has a file with 3 jobs (SC-001).

    The flag of the scaled fallback row is true only for the 6 faults of
    ``ex_advanced_1_map_with_faults``.
    """
    assert len(fixtures.FAULT_CASES) == 14
    assert len(fixtures.FAULT_CASES["ex_advanced_1_map_with_faults"]) == 6
    for case, faults in fixtures.FAULT_CASES.items():
        for fault in faults:
            content = json.loads((fixtures.OUT / f"{case}__{fault}.json").read_text("utf-8"))
            assert content["feature"] == fault
            assert content["order"] == [0, 2, 1]
            assert len(content["jobs"]) == 3
            assert content["scaled_fallback_row"] == (case == "ex_advanced_1_map_with_faults")


def _read(name: str) -> dict:
    """Read one fixture file.

    Parameters
    ----------
    name : str
        Name of the file, without ``.json``.

    Returns
    -------
    dict
        The content of the file.
    """
    return json.loads((fixtures.OUT / f"{name}.json").read_text(encoding="utf-8"))


def test_the_profile_file_has_the_python_profile() -> None:
    """The drag profile file has 81 values and the cubic with a rank 2 constraint set (SC-009)."""
    content = _read("ex_fault_3_drag_displacement__profile")
    gx = np.array(content["gx"])
    np.testing.assert_allclose(gx, np.linspace(-2.0, 2.0, 81), rtol=0, atol=1e-15)
    assert len(content["values"]) == 81
    # The positive side is `ones`: the scale 0.5 times the displacement -1.
    assert content["values"][-1] == -0.5
    rank = content["rank_deficient"]
    rows = [
        [x**3, x**2, x, 1.0] if c["type"] == "value" else [3 * x**2, 2 * x, 1.0, 0.0]
        for c in rank["constraints"]
        for x in (c["x"],)
    ]
    assert np.linalg.matrix_rank(np.array(rows)) < 4
    assert len(rank["w"]) == 4 and len(rank["values"]) == 81
    assert content["underdetermined"]["error"] == "Underdetermined"


def test_the_anisotropy_file_has_the_2_directions() -> None:
    """The anisotropy file has the 2 entries and no analytic orthogonal entry (SC-004)."""
    content = _read("an_fault_throw__anisotropy")
    names = [entry["name"] for entry in content["anisotropy"]]
    assert names == ["fault_trace_anisotropy", "fault_dip_anisotropy"]
    assert [entry["weight"] for entry in content["anisotropy"]] == [1.0, 0.5]
    normal = np.array(content["geometry"]["normal"])
    for entry in content["anisotropy"]:
        direction = np.array(entry["direction"])
        assert math.isclose(np.linalg.norm(direction), 1.0, rel_tol=1e-12)
        assert abs(direction @ normal) < 1e-12 or entry["name"].endswith("dip_anisotropy")
        assert entry["step"] == 1 and entry["scale"] > 0
    # Only the orthogonality rows of the frame members stay.
    assert content["jobs"][0]["orthogonal"] == []


def test_the_updates_file_has_the_explicit_recipe() -> None:
    """The explicit recipe has all derived items, the 2 new values and anisotropy 0 (SC-004)."""
    content = _read("ex_fault_4_minor_axis_3__updates")
    settings = content["recipe"]["model"]["features"][0]["settings"]
    assert content["updates"] == [
        {"fault_minor_axis": 4.0},
        {"fault_centre": [5.0, 5.0, 4.0]},
    ]
    assert content["recipe"]["model"]["features"][0]["geometry_updates"] == []
    assert settings["minor_axis"] == 4.0 and settings["fault_center"] == [5.0, 5.0, 4.0]
    assert settings["fault_trace_anisotropy"] == 0.0 == settings["fault_dip_anisotropy"]
    for key in ("fault_normal_vector", "fault_slip_vector", "major_axis", "intermediate_axis"):
        assert key in settings
    assert content["geometry"]["center"] == [5.0, 5.0, 4.0]
    assert content["geometry"]["minor_axis"] == 4.0


@pytest.mark.parametrize(
    ("name", "key", "value"),
    [
        ("inline_fault_points_pitch", "points", True),
        ("inline_fault_points_pitch", "fault_pitch", 60.0),
        ("inline_fault_force_mesh", "force_mesh_geometry", True),
    ],
)
def test_the_inline_recipe_is_in_the_file(name: str, key: str, value: object) -> None:
    """The inline fixtures hold their recipe with the setting that no golden case uses.

    Parameters
    ----------
    name : str
        Name of the file.
    key : str
        Setting of the fault.
    value : object
        Value of the setting.
    """
    content = _read(name)
    assert content["recipe"]["model"]["data_source"]["kind"] == "inline"
    assert content["recipe"]["model"]["features"][0]["settings"][key] == value
    assert len(content["jobs"]) == 3


def test_there_is_one_fields_file_for_each_faulted_case() -> None:
    """Each faulted case has a fields file with the digest of its recipe (SC-001).

    The file holds only the fields of the faults and of the sources of their cuts.
    The faulted foliations have the names of their faults in ``order``.
    """
    assert len(fixtures.FAULTED_CASES) == 13
    for case, features in fixtures.FAULTED_CASES.items():
        recipe = read_recipe_file(fixtures.CASE_FOLDER / case / "recipe.yaml")
        with np.load(fixtures.OUT / f"{case}__faults.fields.npz") as archive:
            metadata = json.loads(str(archive["__metadata__"]))
        assert metadata["recipe_sha256"] == recipe_digest(recipe), case
        names = set(metadata["fields"])
        assert {f"{fault}__{c}" for fault in fixtures.FAULT_CASES[case] for c in range(3)} <= names
        assert not names & set(features), case
        for item in recipe["model"]["features"]:
            if item["name"] in features:
                assert _read(f"{case}__{item['name']}")["order"] == item["faults"], case


def test_the_pli_file_has_a_mesh_support() -> None:
    """The PLI reference of ``an_fault_throw`` has a mesh support and the fault order."""
    content = _read("an_fault_throw__strati_pli")
    assert content["method"] == "pli" and content["support"] == "tetra_p1"
    assert content["order"] == ["fault"]


@pytest.mark.parametrize("name", fixtures.NAMES)
def test_instruction_fixture_is_current(name: str) -> None:
    """The file equals a new file of the same name.

    Parameters
    ----------
    name : str
        A case name, ``<case>__<feature>`` or ``rotated_box``.
    """
    new = json.loads(json.dumps(fixtures.build(name), allow_nan=False))
    old = json.loads((fixtures.OUT / f"{name}.json").read_text(encoding="utf-8"))
    _compare(new, old, name)


@pytest.mark.parametrize("name", ["an_flat_layers", "ex_fold_1_foliation"])
def test_python_loads_the_built_model(
    name: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Python loads the model that the Rust engine builds and saves (SC-005).

    The case ``an_flat_layers`` uses FDI and ``ex_fold_1_foliation`` uses PLI. Python
    does not solve: its values come from the saved fields. The test skips only if cargo
    is not on the PATH.

    Parameters
    ----------
    name : str
        Name of the case folder.
    tmp_path : pathlib.Path
        The folder of the saved files.
    monkeypatch : pytest.MonkeyPatch
        Makes a build in Python an error.
    """
    cargo = shutil.which("cargo")
    if cargo is None:
        pytest.skip("cargo is not on the PATH")
    from LoopStructural import GeologicalModel
    from LoopStructural.modelling.features.builders import GeologicalFeatureBuilder

    saved = tmp_path / "recipe.yaml"
    command = [cargo, "run", "--release", "-p", "loop-model-core", "--example", "build_recipe"]
    command += ["--", fixtures.CASE_FOLDER / name / "recipe.yaml", saved]
    subprocess.run(command, cwd=fixtures.ROOT, check=True)
    assert saved.with_name("recipe.fields.npz").exists()
    rust = json.loads(saved.with_name("recipe.yaml.values.json").read_text(encoding="utf-8"))

    def no_build(*args: object, **kwargs: object) -> None:
        """Fail the test: the saved fields make a build unnecessary."""
        pytest.fail("Python built a feature")

    monkeypatch.setattr(GeologicalFeatureBuilder, "build", no_build)
    model = GeologicalModel.load_recipe(saved)
    points = np.array(rust["points"]).reshape(-1, 3)
    assert list(rust["features"]) == [fixtures.CASES[name]]
    for feature, values in rust["features"].items():
        assert feature in model.feature_name_index
        expected = np.array(values, dtype=float)  # null becomes NaN
        assert np.isfinite(expected).any()
        np.testing.assert_allclose(
            model.evaluate_feature_value(feature, points),
            expected,
            rtol=0,
            atol=1e-8 * rust["size"],
        )


def test_python_loads_a_faulted_model(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Python loads the faulted model that the Rust engine builds and saves (SC-005).

    The case is ``ex_basic_7_fault_parameters_a``. Python does not solve: its foliation
    values and fault displacements come from the saved fields. NaN equals NaN. The test
    skips only if cargo is not on the PATH.

    Parameters
    ----------
    tmp_path : pathlib.Path
        The folder of the saved files.
    monkeypatch : pytest.MonkeyPatch
        Makes a build in Python an error.
    """
    cargo = shutil.which("cargo")
    if cargo is None:
        pytest.skip("cargo is not on the PATH")
    from LoopStructural import GeologicalModel
    from LoopStructural.modelling.features.builders import GeologicalFeatureBuilder

    saved = tmp_path / "recipe.yaml"
    command = [cargo, "run", "--release", "-p", "loop-model-core", "--example", "build_recipe"]
    command += ["--", fixtures.CASE_FOLDER / "ex_basic_7_fault_parameters_a" / "recipe.yaml", saved]
    subprocess.run(command, cwd=fixtures.ROOT, check=True)
    rust = json.loads(saved.with_name("recipe.yaml.values.json").read_text(encoding="utf-8"))

    def no_build(*args: object, **kwargs: object) -> None:
        """Fail the test: the saved fields make a build unnecessary."""
        pytest.fail("Python built a feature")

    monkeypatch.setattr(GeologicalFeatureBuilder, "build", no_build)
    model = GeologicalModel.load_recipe(saved)
    points = np.array(rust["points"]).reshape(-1, 3)
    atol = 1e-8 * rust["size"]
    assert rust["features"] and rust["displacement"]
    finite = 0
    for feature, values in rust["features"].items():
        expected = np.array(values, dtype=float)  # null becomes NaN
        actual = np.asarray(model.evaluate_feature_value(feature, points), dtype=float)
        assert np.array_equal(np.isnan(actual), np.isnan(expected)), feature
        np.testing.assert_allclose(actual, expected, rtol=0, atol=atol, err_msg=feature)
        finite += int(np.isfinite(expected).sum())
    assert finite > 0
    largest = 0.0
    for fault, values in rust["displacement"].items():
        expected = np.array(values, dtype=float)
        actual = np.asarray(model[fault].evaluate_displacement(points), dtype=float)
        assert np.array_equal(np.isnan(actual), np.isnan(expected)), fault
        np.testing.assert_allclose(actual, expected, rtol=0, atol=atol, err_msg=fault)
        largest = max(largest, float(np.nanmax(np.abs(expected))))
    assert largest > 0.0


@pytest.mark.parametrize("interpolator", ["FDI", "PLI"])
def test_python_loads_an_unconformity_model(
    interpolator: str, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Python loads the unconformity model that the Rust engine saves (SC-005).

    The two foliations have NaN values out of their extents. Python must give NaN at the
    same points as Rust. Python does not solve: its values come from the saved fields.
    The test skips only if cargo is not on the PATH.

    Parameters
    ----------
    interpolator : str
        Interpolator type of the two foliations.
    tmp_path : pathlib.Path
        The folder of the input files and the saved files.
    monkeypatch : pytest.MonkeyPatch
        Makes a build in Python an error.
    """
    cargo = shutil.which("cargo")
    if cargo is None:
        pytest.skip("cargo is not on the PATH")
    from LoopStructural import GeologicalModel
    from LoopStructural.modelling.features.builders import GeologicalFeatureBuilder

    case = fixtures.CASE_FOLDER / "an_erosional_unconformity"
    recipe = yaml.safe_load((case / "recipe.yaml").read_text(encoding="utf-8"))
    for item in recipe["model"]["features"]:
        item["settings"].update(interpolatortype=interpolator, nelements=2000)
    source = tmp_path / "input.yaml"
    source.write_text(yaml.safe_dump(recipe), encoding="utf-8")
    shutil.copy(case / "data.csv", tmp_path / "data.csv")

    saved = tmp_path / "recipe.yaml"
    command = [cargo, "run", "--release", "-p", "loop-model-core", "--example", "build_recipe"]
    command += ["--", source, saved]
    subprocess.run(command, cwd=fixtures.ROOT, check=True)
    assert saved.with_name("recipe.fields.npz").exists()
    rust = json.loads(saved.with_name("recipe.yaml.values.json").read_text(encoding="utf-8"))

    def no_build(*args: object, **kwargs: object) -> None:
        """Fail the test: the saved fields make a build unnecessary."""
        pytest.fail("Python built a feature")

    monkeypatch.setattr(GeologicalFeatureBuilder, "build", no_build)
    model = GeologicalModel.load_recipe(saved)
    points = np.array(rust["points"]).reshape(-1, 3)
    assert sorted(rust["features"]) == ["lower", "upper"]
    for feature, values in rust["features"].items():
        assert feature in model.feature_name_index
        expected = np.array(values, dtype=float)  # null becomes NaN
        # Both types of value are necessary to check the extent of the feature.
        assert np.isfinite(expected).any(), feature
        assert np.isnan(expected).any(), feature
        # assert_allclose also fails if the NaN values are not at the same points.
        np.testing.assert_allclose(
            model.evaluate_feature_value(feature, points),
            expected,
            rtol=0,
            atol=1e-8 * rust["size"],
            err_msg=feature,
        )
