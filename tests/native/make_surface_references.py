"""Write the Python surface references for the Rust golden tests.

For each case of ``CASES`` this script loads ``recipe.yaml`` from
``tests/model_golden/cases/<case>``, builds the model with Python (the native
build is off, as for the ``python-build`` engine of the golden suite) and
writes ``surfaces.npz`` in the same folder.

Arrays of ``surfaces.npz``:

* ``surface_names``: the names of the stratigraphic surfaces, then of the
  fault surfaces, in Python order. The case ``an_dipping_plane`` has 3 more
  surfaces of ``feature.surfaces(3)``.
* ``v{i}``, ``t{i}``: vertices (float64) and triangles (int32) of surface i.
* ``feature{i}``, ``value{i}``: feature name (text) and isovalue (float).
* ``nodes__<feature>``: values at the nodes of the surface grid, x fastest.
* ``block_ids``: unit ids at the centres of 100 x 100 x 50 cells, x fastest.
* ``nsteps``, ``origin``, ``maximum``: the grid of the box.

Run it from the repository root:
``.venv/bin/python tests/native/make_surface_references.py``

Options: ``--case <name>`` writes one case. ``--time <case>`` prints the wall
time of the surface build of one case. It does not write a file.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import sys
import time

# One thread for all timing runs. This must be set before numpy loads.
if "--time" in sys.argv:
    for _name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"):
        os.environ[_name] = "1"

import numpy as np

from LoopStructural.modelling.core.geological_model import GeologicalModel

ROOT = pathlib.Path(__file__).resolve().parents[2]
CASES_DIR = ROOT / "tests" / "model_golden" / "cases"
CASES = [
    "an_flat_layers",
    "an_dipping_plane",
    "an_erosional_unconformity",
    "ex_basic_4_multiple_groups",
    "ex_basic_5_using_stratigraphic_column",
    "an_fault_throw",
    "an_fault_tip",
    "ex_basic_6_unconformities_and_faults",
    "ex_basic_7_fault_parameters_a",
    "ex_basic_7_fault_parameters_b",
    "ex_basic_7_fault_parameters_c",
    "ex_basic_7_fault_parameters_d",
    "ex_advanced_1_map_with_faults",
    "ex_fault_1_fault_only",
    "ex_fault_2_fault_network",
    "an_fault_splay",
]
BLOCK_CELLS = (100, 100, 50)
EXTRA_CASE = "an_dipping_plane"
EXTRA_SURFACES = 3
MAX_TOTAL_BYTES = 50 * 1000 * 1000

# A surface item: the surface, the feature name and the isovalue.
Item = tuple[object, str, float]


def build_model(case: str) -> GeologicalModel:
    """Build one case with the Python build.

    Parameters
    ----------
    case : str
        Name of the case folder.

    Returns
    -------
    GeologicalModel
        The built model. The native model and the native build are off.
    """
    model = GeologicalModel.load_recipe(CASES_DIR / case / "recipe.yaml", solved_fields=False)
    model._native_model_enabled = False
    model._native_build_enabled = False
    model.update()
    return model


def collect_surfaces(model: GeologicalModel, case: str) -> list[Item]:
    """Make the surfaces of a model in Python order.

    Parameters
    ----------
    model : GeologicalModel
        The built model.
    case : str
        Name of the case. The case ``an_dipping_plane`` gets more surfaces.

    Returns
    -------
    list of tuple
        For each surface: the surface, the feature name, the isovalue.
        First the stratigraphic surfaces, then the fault surfaces.
    """
    items: list[Item] = []
    isovalues = model.stratigraphic_column.get_isovalues(where="bottom")
    for surface in model.get_stratigraphic_surfaces():
        # A surface with no vertex has no values. Take the value of the column.
        unit = isovalues[surface.name]
        items.append((surface, unit["group"], float(unit["value"])))
    for surface in model.get_fault_surfaces():
        items.append((surface, surface.name, 0.0))
    if case == EXTRA_CASE:
        feature = model.get_feature_by_name("strati")
        for surface in feature.surfaces(EXTRA_SURFACES, model.bounding_box):
            items.append((surface, feature.name, float(surface.values[0])))
    return items


def node_values(model: GeologicalModel, name: str) -> np.ndarray:
    """Evaluate a feature at the nodes of the surface grid.

    The regions of the feature that refer to the feature itself are off
    during the evaluation. This is the same as in ``feature.surfaces``.

    Parameters
    ----------
    model : GeologicalModel
        The built model.
    name : str
        Feature name.

    Returns
    -------
    numpy.ndarray
        Float32 values at the nodes, x fastest.
    """
    box = model.bounding_box
    feature = model.get_feature_by_name(name)
    regions = feature.regions
    try:
        feature.regions = [
            r
            for r in regions
            if getattr(r, "name", None) != feature.name
            and getattr(getattr(r, "parent", None), "name", None) != feature.name
        ]
        values = feature.evaluate_value(box.regular_grid(local=False, order="C"))
    finally:
        feature.regions = regions
    grid = np.asarray(values, dtype=float).reshape(tuple(int(n) for n in box.nsteps), order="C")
    return grid.ravel(order="F").astype(np.float32)


def block_ids(model: GeologicalModel) -> np.ndarray:
    """Evaluate the unit ids at the cell centres of the block model.

    Parameters
    ----------
    model : GeologicalModel
        The built model.

    Returns
    -------
    numpy.ndarray
        Int16 unit ids, x fastest.
    """
    box = model.bounding_box
    origin = np.asarray(box.origin, dtype=float)
    size = (np.asarray(box.maximum, dtype=float) - origin) / np.asarray(BLOCK_CELLS)
    axes = [origin[k] + (np.arange(BLOCK_CELLS[k]) + 0.5) * size[k] for k in range(3)]
    grid = np.meshgrid(*axes, indexing="ij")
    xyz = np.stack([g.ravel(order="F") for g in grid], axis=1)
    return np.asarray(model.evaluate_model(xyz)).astype(np.int16)


def make_arrays(case: str) -> tuple[dict[str, np.ndarray], int]:
    """Make all arrays of ``surfaces.npz`` for one case.

    Parameters
    ----------
    case : str
        Name of the case.

    Returns
    -------
    dict
        The arrays by name.
    int
        The number of surfaces.
    """
    model = build_model(case)
    items = collect_surfaces(model, case)
    box = model.bounding_box
    arrays: dict[str, np.ndarray] = {
        "surface_names": np.array([s.name for s, _, _ in items], dtype=str),
        "nsteps": np.asarray(box.nsteps, dtype=np.int64),
        "origin": np.asarray(box.origin, dtype=np.float64),
        "maximum": np.asarray(box.maximum, dtype=np.float64),
    }
    for i, (surface, feature, value) in enumerate(items):
        arrays[f"v{i}"] = np.asarray(surface.vertices, dtype=np.float64)
        arrays[f"t{i}"] = np.asarray(surface.triangles, dtype=np.int32)
        arrays[f"feature{i}"] = np.array(feature, dtype=str)
        arrays[f"value{i}"] = np.array(value, dtype=np.float64)
    for feature in dict.fromkeys(f for _, f, _ in items):
        arrays[f"nodes__{feature}"] = node_values(model, feature)
    arrays["block_ids"] = block_ids(model)
    return arrays, len(items)


def write_case(case: str) -> tuple[pathlib.Path, int]:
    """Write ``surfaces.npz`` for one case.

    Parameters
    ----------
    case : str
        Name of the case.

    Returns
    -------
    pathlib.Path
        The path of the file.
    int
        The number of surfaces.
    """
    arrays, count = make_arrays(case)
    path = CASES_DIR / case / "surfaces.npz"
    np.savez_compressed(path, **arrays)
    return path, count


def time_case(case: str) -> float:
    """Measure the surface build time of one case on a grid of 100 x 100 x 50 nodes.

    The model is built first. The grid is then set to 100 x 100 x 50 nodes.
    The timer starts after the grid is set.

    Parameters
    ----------
    case : str
        Name of the case.

    Returns
    -------
    float
        Wall time in seconds of the stratigraphic and fault surfaces.
    """
    model = build_model(case)
    # Set the grid of the timing run. The build is not timed.
    model.bounding_box.nsteps = np.array([100, 100, 50])
    start = time.perf_counter()
    model.get_stratigraphic_surfaces()
    model.get_fault_surfaces()
    return time.perf_counter() - start


def main(argv: list[str] | None = None) -> int:
    """Run the script.

    Parameters
    ----------
    argv : list of str, optional
        Command line arguments. The default is ``sys.argv``.

    Returns
    -------
    int
        Exit code. It is 1 if the files are larger than 50 MB.
    """
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--case", choices=CASES, help="write only this case")
    parser.add_argument("--time", choices=CASES, metavar="CASE", help="print the surface time")
    args = parser.parse_args(argv)
    if args.time:
        print(f"{args.time}: {time_case(args.time):.3f} s (1 thread, 100 x 100 x 50 nodes)")
        return 0
    total = 0
    for case in [args.case] if args.case else CASES:
        path, count = write_case(case)
        size = path.stat().st_size
        total += size
        print(f"{case}: {count} surfaces, {size} bytes", flush=True)
        if total > MAX_TOTAL_BYTES:
            print(f"Total size above 50 MB ({total} bytes). Stop.")
            return 1
    print(f"total: {total} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
