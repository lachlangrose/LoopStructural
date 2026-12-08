"""Convert the text mesh files of loop_common tests to TetGen text files.

Usage: ``python convert_text_mesh_to_tetgen.py SRC_DIR OUT_STEM``

The tool reads ``nodes.txt``, ``elements.txt`` and ``neighbours.txt`` from SRC_DIR.
It writes ``OUT_STEM.node``, ``OUT_STEM.ele`` and ``OUT_STEM.neigh``.
"""

import sys
from pathlib import Path

import numpy as np


def _neighbours_are_valid(elements: np.ndarray, neighbours: np.ndarray) -> bool:
    """Check that neighbour ``i`` is across the face opposite node ``i``.

    Parameters
    ----------
    elements : numpy.ndarray
        Integer array of shape (n, 4) with node indices.
    neighbours : numpy.ndarray
        Integer array of shape (n, 4) with element indices, -1 for a border.

    Returns
    -------
    bool
        True if every neighbour shares the face opposite its node.
    """
    for e, row in enumerate(neighbours):
        for i, nb in enumerate(row):
            face = {int(n) for k, n in enumerate(elements[e]) if k != i}
            if nb < 0:
                continue
            if not face.issubset({int(n) for n in elements[nb]}):
                return False
    return True


def _compute_neighbours(elements: np.ndarray) -> np.ndarray:
    """Compute the neighbour table from the faces of the elements.

    Parameters
    ----------
    elements : numpy.ndarray
        Integer array of shape (n, 4) with node indices.

    Returns
    -------
    numpy.ndarray
        Integer array of shape (n, 4). Entry (e, i) is the element across the face
        opposite node i of element e, or -1 on the border.
    """
    owners = {}
    result = np.full(elements.shape, -1, dtype=int)
    for e, row in enumerate(elements):
        for i in range(4):
            key = tuple(sorted(int(n) for k, n in enumerate(row) if k != i))
            if key in owners:
                oe, oi = owners.pop(key)
                result[e, i] = oe
                result[oe, oi] = e
            else:
                owners[key] = (e, i)
    return result


def main(src_dir: str, out_stem: str) -> None:
    """Write TetGen ``.node``, ``.ele`` and ``.neigh`` files from text mesh files.

    Parameters
    ----------
    src_dir : str
        Directory with ``nodes.txt``, ``elements.txt`` and ``neighbours.txt``.
    out_stem : str
        Output path without extension.
    """
    src = Path(src_dir)
    nodes = np.loadtxt(src / "nodes.txt")
    elements = np.loadtxt(src / "elements.txt").astype(int)
    neighbours = np.loadtxt(src / "neighbours.txt").astype(int)
    if not _neighbours_are_valid(elements, neighbours):
        neighbours = _compute_neighbours(elements)

    with open(f"{out_stem}.node", "w") as f:
        f.write(f"{len(nodes)} 3 0 0\n")
        for i, p in enumerate(nodes):
            f.write(f"{i} {p[0]:.17g} {p[1]:.17g} {p[2]:.17g}\n")
    with open(f"{out_stem}.ele", "w") as f:
        f.write(f"{len(elements)} 4 0\n")
        for i, row in enumerate(elements):
            f.write(f"{i} {row[0]} {row[1]} {row[2]} {row[3]}\n")
    with open(f"{out_stem}.neigh", "w") as f:
        f.write(f"{len(neighbours)} 4\n")
        for i, row in enumerate(neighbours):
            f.write(f"{i} {row[0]} {row[1]} {row[2]} {row[3]}\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
