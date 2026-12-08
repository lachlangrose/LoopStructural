"""Time the Python P1 and P2 interpolators on the claudius data (baseline).

The case is the claudius volume on a split-grid tetrahedral mesh, with value
and normal constraints. A time includes ``setup_interpolator`` (point
location and row build) and ``solve_system("cg")``. It does not include the
build of the mesh or of its lookup table.

Example::

    python scripts/native_mesh_baseline.py
"""

from __future__ import annotations

import logging
import statistics
import time

import numpy as np

from LoopStructural.common.supports import P2UnstructuredTetMesh, TetMesh
from LoopStructural.datasets import load_claudius
from LoopStructural.interpolators import P1Interpolator, P2Interpolator

# Number of cells in x, y and z. The cells are about 100 m long on each side.
NCELLS = np.array([37, 54, 26])
RUNS = 3


def load_constraints() -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Load the claudius constraints in the local frame of the box.

    The local frame has its origin at the minimum corner of the box. It has
    no rotation.

    Returns
    -------
    value : np.ndarray
        Rows ``[x, y, z, value, weight]``.
    normal : np.ndarray
        Rows ``[x, y, z, nx, ny, nz, weight]``.
    length : np.ndarray
        Side lengths of the box.
    """
    data, bb = load_claudius()
    data[["X", "Y", "Z"]] -= bb[0]
    data["w"] = 1.0
    value = data.loc[data["val"].notna(), ["X", "Y", "Z", "val", "w"]]
    normal = data.loc[data["nx"].notna(), ["X", "Y", "Z", "nx", "ny", "nz", "w"]]
    return value.to_numpy(float), normal.to_numpy(float), bb[1] - bb[0]


def run_case(
    name: str,
    interpolator_class: type[P1Interpolator | P2Interpolator],
    support: TetMesh | P2UnstructuredTetMesh,
    value: np.ndarray,
    normal: np.ndarray,
) -> float:
    """Time the setup and solve of one method and print the results.

    Parameters
    ----------
    name : str
        Name of the method in the output.
    interpolator_class : type
        ``P1Interpolator`` or ``P2Interpolator``.
    support : TetMesh or P2UnstructuredTetMesh
        Mesh of the method. All runs use the same mesh.
    value : np.ndarray
        Value constraints.
    normal : np.ndarray
        Normal constraints.

    Returns
    -------
    float
        Median time of the runs in seconds.
    """
    # Build the cached mesh tables before the clock starts.
    support.evaluate_shape(value[:1, :3])
    support.evaluate_shape_derivatives(value[:1, :3])
    _ = (support.nodes, support.elements, support.neighbours, support.shared_element_norm)

    print(f"\n{name}: {support.n_nodes} nodes, {support.elements.shape[0]} tetrahedra")
    times = []
    for run in range(RUNS):
        interpolator = interpolator_class(support)
        interpolator.set_value_constraints(value)
        interpolator.set_normal_constraints(normal)
        wall, cpu = time.perf_counter(), time.process_time()
        interpolator.setup_interpolator()
        setup = time.perf_counter() - wall
        converged = interpolator.solve_system("cg")
        total = time.perf_counter() - wall
        cpu = time.process_time() - cpu
        times.append(total)
        print(
            f"  run {run + 1}: {total:.3f} s (setup {setup:.3f} s, solve {total - setup:.3f} s, "
            f"CPU/wall {cpu / total:.2f}, converged {converged})",
            flush=True,
        )
    rows = {key: c["matrix"].shape[0] for key, c in interpolator.constraints.items()}
    print(f"  rows: {sum(rows.values())} {rows}")
    median = statistics.median(times)
    print(f"  times  {', '.join(f'{t:.3f}' for t in times)} s")
    print(f"  median {median:.3f} s")
    return median


def main() -> None:
    """Build the meshes, time both methods and print the SC-004 target."""
    logging.disable(logging.INFO)
    value, normal, length = load_constraints()
    step = length / NCELLS
    print(f"cells {NCELLS.tolist()} = {NCELLS.prod()}, cell size {step.round(4).tolist()}")
    print(f"constraints: {value.shape[0]} value, {normal.shape[0]} normal")

    mesh = {"origin": np.zeros(3), "step_vector": step, "nsteps_cells": NCELLS}
    p1 = run_case("Python P1", P1Interpolator, TetMesh(**mesh), value, normal)
    run_case("Python P2", P2Interpolator, P2UnstructuredTetMesh(**mesh), value, normal)
    print(f"\nSC-004 target (0.25 x P1 median): {0.25 * p1:.3f} s")


if __name__ == "__main__":
    main()
