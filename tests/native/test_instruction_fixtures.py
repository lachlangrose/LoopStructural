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
