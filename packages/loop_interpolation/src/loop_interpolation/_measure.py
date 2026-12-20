"""Measure factors of the elements and the faces of a support (spec 029)."""

from __future__ import annotations

import numpy as np


def reference_volume(support) -> float:
    """Return the measure of the node box of `support` divided by its element count.

    The box is the axis-aligned box of `support.nodes` (local frame), in
    `support.dimension` dimensions.

    Parameters
    ----------
    support : object
        Support with `nodes`, `n_elements` and `dimension`.

    Returns
    -------
    float
        Box measure / element count.
    """
    nodes = np.asarray(support.nodes, dtype=float)[:, : support.dimension]
    box = np.prod(nodes.max(axis=0) - nodes.min(axis=0))
    return float(box / support.n_elements)


def _check(measure: np.ndarray, message) -> None:
    """Raise a ValueError for the first measure that is <= 0 or not finite."""
    bad = np.flatnonzero(~(np.isfinite(measure) & (measure > 0)))
    if bad.size:
        raise ValueError(message(int(bad[0]), measure[bad[0]]))


def element_volume_factors(support, elements: np.ndarray | None = None) -> np.ndarray:
    """Return `support.element_size[elements] / reference_volume(support)`.

    Parameters
    ----------
    support : object
        Support with `element_size`.
    elements : np.ndarray, optional
        Element indices. None means all elements.

    Returns
    -------
    np.ndarray
        One factor for each element.

    Raises
    ------
    ValueError
        If a measure is <= 0 or not finite.
    """
    size = np.asarray(support.element_size, dtype=float)
    if size.ndim == 0:
        size = np.full(support.n_elements, float(size))
    ids = np.arange(size.size) if elements is None else np.asarray(elements)
    if elements is not None:
        size = size[elements]
    # The message names the element, not its place in `elements`.
    _check(size, lambda i, m: f"element {ids[i]} has a measure of {m}")
    return size / reference_volume(support)


def face_area_factors(support) -> np.ndarray:
    """Return `support.shared_element_size` divided by its mean.

    The mean area is the reference area, so the mean factor is 1.

    Parameters
    ----------
    support : object
        Support with `shared_element_size` and `shared_element_relationships`.

    Returns
    -------
    np.ndarray
        One value for each row of `support.shared_element_relationships`.

    Raises
    ------
    ValueError
        If a measure is <= 0 or not finite.
    """
    area = np.asarray(support.shared_element_size, dtype=float)
    pairs = getattr(support, "shared_element_relationships", None)

    def message(k, m):
        a, b = (pairs[k, 0], pairs[k, 1]) if pairs is not None else ("?", "?")
        return f"face {k} (elements {a} and {b}) has a measure of {m}"

    _check(area, message)
    return area / area.mean()
