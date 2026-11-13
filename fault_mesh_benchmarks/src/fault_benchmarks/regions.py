"""Regions of a case: connected volumes of one series, one unit and one fault block.

A region is a connected set of points that have the same label

    (series, unit, block)

where the series is the youngest series visible at the point (an older
series exists only below the unconformities of the younger ones), the unit
is the interval of the series isovalues that holds the block field, and the
block is the side of each fault of the series. Where a fault moves no point
(beyond its tip line) its side is set to 0, so the two blocks of that fault
are one region there, as in a mesh.

The labels are evaluated on a regular grid and the regions are the
6-connected components of equal labels. A region thinner than the grid
spacing can be missed by a grid, so the list is made at the volume grid and
at a grid ``refine`` times finer; the finer list is the reference, and the
two counts are both written so that a reader sees where they differ.
"""

from __future__ import annotations

import numpy as np

from .builder import BuiltCase
from .fields import SideFunctions, block_label, sign_patterns, tip_function

CHUNK = 500_000


def _grid(n: int) -> np.ndarray:
    """Nodes of the unit cube, x fastest (the order of the volume arrays)."""
    a = np.linspace(0.0, 1.0, n)
    X, Y, Z = np.meshgrid(a, a, a, indexing="ij")
    return np.stack([X.ravel(order="F"), Y.ravel(order="F"), Z.ravel(order="F")], axis=1)


def _chunked(fn, pts: np.ndarray) -> np.ndarray:
    return np.concatenate([np.asarray(fn(pts[i:i + CHUNK])) for i in range(0, len(pts), CHUNK)])


def node_labels(built: BuiltCase, sides: SideFunctions, n: int):
    """Label every node of an n^3 grid; returns (labels, table) with label -1 outside."""
    pts = _grid(n)
    labels = np.full(len(pts), -1, dtype=np.int64)
    table: dict[int, dict] = {}
    claimed = np.zeros(len(pts), dtype=bool)
    tips = {}
    for fs in built.spec.faults:
        t = _chunked(lambda p, name=fs.name: _tip_or_inf(built, name, p), pts)
        tips[fs.name] = t
    for si, ss in enumerate(built.spec.series):
        feat = built.series[ss.name]
        names = list(ss.faults)
        visible = ~np.isnan(_chunked(lambda p: feat.evaluate_value(p), pts))
        free = visible & ~claimed
        claimed |= visible
        sign = {nm: _chunked(lambda p, nm=nm: np.where(sides(nm, p) >= 0, 1, -1), pts)
                for nm in names}
        isos = np.sort(np.asarray(ss.isovalues, dtype=float))
        for pattern in sign_patterns(built, names):
            inside = free.copy()
            for nm, s in pattern.items():
                inside &= sign[nm] == s
            if not inside.any():
                continue
            v = np.full(len(pts), np.nan)
            v[inside] = _chunked(
                lambda p: feat.evaluate_value(p, ignore_regions=True, block=pattern or None),
                pts[inside],
            )
            unit = np.digitize(v[inside], isos)
            # Side 0 where the fault moves nothing (beyond its tip).
            code = np.zeros(inside.sum(), dtype=np.int64)
            for j, nm in enumerate(names):
                s = np.full(inside.sum(), pattern[nm], dtype=np.int64)
                s[tips[nm][inside] <= 0] = 0
                code = code * 3 + (s + 1)
            lab = (si * 1000 + unit) * 3 ** max(len(names), 1) + code
            labels[inside] = lab
            for value, u, c in zip(*np.unique(np.stack([lab, unit, code]), axis=1)):
                sides_ = {}
                rest = int(c)
                for nm in reversed(names):
                    sides_[nm] = rest % 3 - 1
                    rest //= 3
                sides_ = {nm: sides_[nm] for nm in names}
                table[int(value)] = {"series": ss.name, "unit_in_series": int(u),
                                     "block": block_label({k: v for k, v in sides_.items() if v}),
                                     "sides": sides_}
    return labels, table


def _tip_or_inf(built, name, pts):
    t = tip_function(built, name, pts)
    return np.full(len(pts), np.inf) if t is None else t


def region_list(built: BuiltCase, sides: SideFunctions, n: int, refine: int = 4) -> dict:
    """Regions at the volume grid (n nodes per axis) and at a grid refined ``refine`` times."""
    from scipy import ndimage

    out = {}
    for key, m in (("volume_grid", n), ("refined_grid", refine * (n - 1) + 1)):
        labels, table = node_labels(built, sides, m)
        cube = labels.reshape((m, m, m), order="F")
        regions = []
        for value, info in sorted(table.items()):
            comp, count = ndimage.label(cube == value)
            sizes = np.bincount(comp.ravel())[1:]
            for c in range(count):
                regions.append({**info, "nodes": int(sizes[c])})
        out[key] = {"nodes_per_axis": m, "count": len(regions), "regions": regions}
    out["note"] = ("regions are 6-connected components of (series, unit, block) node labels; "
                   "a region thinner than the spacing of a grid can be missed by that grid")
    return out
