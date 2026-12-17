"""Second-reader test of the VTK export of the Rust engine (spec 027, task T016).

The example ``export_surfaces`` writes the surfaces and the block model of a
recipe as VTK XML files and the same arrays as ``expected.npz``. This test reads
the files with the VTK library and compares the arrays. The tolerance of a
coordinate is 1e-9 times the largest side of the model box.
"""

from __future__ import annotations

import pathlib
import subprocess

import numpy as np
import pytest

vtk = pytest.importorskip("vtk")
from vtk.util.numpy_support import vtk_to_numpy

ROOT = pathlib.Path(__file__).resolve().parents[2]
CRATE = ROOT / "packages" / "loop_model_core"
CASES = ROOT / "tests" / "model_golden" / "cases"
CASE_NAMES = ["an_flat_layers", "an_fault_throw", "an_erosional_unconformity"]


def _cargo(*args: str) -> None:
    """Run ``cargo`` in the crate folder and fail the test if it fails.

    Parameters
    ----------
    *args : str
        The arguments of ``cargo``.
    """
    result = subprocess.run(
        ["cargo", *args], cwd=CRATE, capture_output=True, text=True, check=False
    )
    assert result.returncode == 0, result.stdout + result.stderr


def _export(case: str, out: pathlib.Path) -> None:
    """Make the version 3 recipe of a case and export it.

    Parameters
    ----------
    case : str
        The name of the golden case.
    out : pathlib.Path
        The output folder. It holds the recipe and the exported files.
    """
    out.mkdir(parents=True, exist_ok=True)
    recipe = out / "recipe.yaml"
    _cargo(
        "run",
        "--release",
        "--example",
        "convert_recipe",
        "--",
        str(CASES / case / "recipe.yaml"),
        str(recipe),
        "--accept-differences",
    )
    _cargo(
        "run",
        "--release",
        "--example",
        "export_surfaces",
        "--",
        str(recipe),
        str(out / "files"),
    )


def _read_poly(path: pathlib.Path) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Read a ``.vtp`` file.

    Parameters
    ----------
    path : pathlib.Path
        The file to read.

    Returns
    -------
    tuple of numpy.ndarray
        The vertices (n, 3), the triangles (m, 3) and the normals (n, 3).
    """
    reader = vtk.vtkXMLPolyDataReader()
    reader.SetFileName(str(path))
    reader.Update()
    poly = reader.GetOutput()
    vertices = vtk_to_numpy(poly.GetPoints().GetData())
    cells = vtk_to_numpy(poly.GetPolys().GetConnectivityArray()).reshape(-1, 3)
    normals = vtk_to_numpy(poly.GetPointData().GetArray("normals"))
    return vertices, cells, normals


def _read_image(
    path: pathlib.Path,
) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Read a ``.vti`` file.

    Parameters
    ----------
    path : pathlib.Path
        The file to read.

    Returns
    -------
    tuple of numpy.ndarray
        The unit ids, the origin, the spacing and the cell counts.
    """
    reader = vtk.vtkXMLImageDataReader()
    reader.SetFileName(str(path))
    reader.Update()
    image = reader.GetOutput()
    ids = vtk_to_numpy(image.GetCellData().GetArray("unit_id"))
    cells = np.array(image.GetDimensions()) - 1
    return ids, np.array(image.GetOrigin()), np.array(image.GetSpacing()), cells


@pytest.mark.parametrize("case", CASE_NAMES)
def test_vtk_reads_the_exported_files(case: str, tmp_path: pathlib.Path) -> None:
    """VTK reads the files of the example and the arrays equal ``expected.npz``.

    Parameters
    ----------
    case : str
        The name of the golden case.
    tmp_path : pathlib.Path
        The temporary folder of the test.
    """
    _export(case, tmp_path)
    files = tmp_path / "files"
    expected = np.load(files / "expected.npz")
    count = 0
    while f"name{count}" in expected.files:
        count += 1
    assert count > 0
    side = float(np.max(expected["cell_sizes"] * expected["cells"]))
    tol = 1e-9 * side
    for i in range(count):
        stem = bytes(expected[f"name{i}"]).decode("utf-8")
        vertices, triangles, normals = _read_poly(files / f"{stem}.vtp")
        np.testing.assert_allclose(vertices, expected[f"v{i}"], rtol=0, atol=tol)
        np.testing.assert_array_equal(triangles, expected[f"t{i}"])
        np.testing.assert_allclose(normals, expected[f"n{i}"], rtol=0, atol=1e-9)
    ids, origin, spacing, cells = _read_image(files / "block_model.vti")
    np.testing.assert_array_equal(cells, expected["cells"])
    np.testing.assert_allclose(origin, expected["origin"], rtol=0, atol=tol)
    np.testing.assert_allclose(spacing, expected["cell_sizes"], rtol=0, atol=tol)
    np.testing.assert_array_equal(ids, expected["unit_id"])
