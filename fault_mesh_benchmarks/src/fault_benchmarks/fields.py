"""Block-local (one-sided) evaluation of faulted LoopStructural fields.

A faulted field is discontinuous across each fault. Contouring it on a grid
smears the offset across the cells that the fault cuts. To avoid this, the
benchmark evaluates, for every fault block, a *smooth extension* of that
block's field over the whole domain:

    v_sigma(p) = v(restore_sigma(p))

where ``restore_sigma`` treats every point as if it were on side ``sigma_i``
of each fault i (the fault frame coordinate gx_i(p) is replaced by
``sigma_i * |gx_i(p)|``, a mirror extension), so the displacement profile is
continuous across the fault surface. Inside its own block, v_sigma equals the
LoopStructural field exactly.

LoopStructural evaluates a block with the keyword ``block`` (a dict of fault
names to +1 / -1 / 0; ``GeologicalModel.evaluate_feature_block_value``). The
block is an argument, not a patch, so nothing here changes the model.

Each block is the set ``{p : sigma_i * s_i(p) >= 0 for all i}`` where s_i is
the side function of fault i. For an abutting fault (it exists only where
``side * gx_j > 0``) the side function is the continuous CSG expression
``max(-side*gx_j, gx_i)``, so the block surfaces can be clipped with linear
interpolation without a jump.
"""

from __future__ import annotations

import itertools

import numpy as np

from .builder import BuiltCase, restore


def raw_frame(fault, pts: np.ndarray, coord: int = 0, block: dict | None = None) -> np.ndarray:
    """Fault frame coordinate without the fault regions, in the block of its parents."""
    return np.asarray(fault.evaluate_frame_value(pts, coord, block=block or None), dtype=float)


def tip_function(built: BuiltCase, name: str, pts: np.ndarray, block: dict | None = None):
    """t(p) = min(1 - |g|) over the frame coordinates that carry a tip, or None.

    t > 0 where the fault displaces points (inside the tip loop, projected
    along the fault normal); t <= 0 where its displacement is exactly zero.
    LoopStructural gives it (``FaultSegment.evaluate_tip_value``); a fault
    without a tip gives inf there and None here.
    """
    t = np.asarray(built.faults[name].evaluate_tip_value(pts, block=block or None), dtype=float)
    if np.all(np.isinf(t)):
        return None
    return t


class SideFunctions:
    """Continuous side functions s_i(p) for the faults of one case.

    s_i >= 0 is the hanging-wall block of fault i (the canonical block where
    the fault does not exist). Two cases restrict the footwall block:

    * abutment on fault j (side s): the fault exists only where s*gx_j > 0;
    * a finite fault (tip): the fault displaces points only where t > 0. The
      footwall block stops at t = -margin, a little outside the tip, where both
      block fields are exactly equal; the two blocks of a horizon then share
      identical triangles there and are merged into one surface.

    ``block`` gives the side of the faults that displace fault i (its frame is
    evaluated in that block).
    """

    def __init__(self, built: BuiltCase, cell: float | None = None):
        self.built = built
        self.cell = cell

    def tip_margin(self, name: str) -> float:
        """Margin in t units: two cell diagonals."""
        if self.cell is None:
            return 0.0
        fs = self.built.spec.fault(name)
        radius = min(fs.major_axis, fs.intermediate_axis)
        return 2.0 * np.sqrt(3.0) * self.cell / radius

    def __call__(self, name: str, pts: np.ndarray, block: dict | None = None) -> np.ndarray:
        fs = self.built.spec.fault(name)
        fault = self.built.faults[name]
        out = raw_frame(fault, pts, block=block)
        if fs.abuts is not None:
            other, side = fs.abuts
            a = side * raw_frame(self.built.faults[other], pts, block=block)
            out = np.maximum(-a, out)
        t = tip_function(self.built, name, pts, block=block)
        if t is not None:
            out = np.maximum(out, -(t + self.tip_margin(name)))
        return np.nan_to_num(out, nan=1.0)


def sign_patterns(built: BuiltCase, fault_names: list[str]) -> list[dict[str, int]]:
    """All side patterns over ``fault_names`` that can exist.

    An abutting fault whose host side is excluded by the pattern can only
    take the canonical +1 side (it is absent there).
    """
    spec = built.spec
    out = []
    for signs in itertools.product((1, -1), repeat=len(fault_names)):
        pat = dict(zip(fault_names, signs))
        ok = True
        for n, s in pat.items():
            fs = spec.fault(n)
            if fs.abuts and fs.abuts[0] in pat and pat[fs.abuts[0]] != fs.abuts[1] and s == -1:
                ok = False
        if ok:
            out.append(pat)
    return out


def block_label(pattern: dict[str, int]) -> str:
    if not pattern:
        return "all"
    return "_".join(f"{n}{'+' if s > 0 else '-'}" for n, s in pattern.items())


def actual_pattern(built: BuiltCase, sides: SideFunctions, names: list[str], pts) -> np.ndarray:
    """Per point sign (+1/-1) for each fault in ``names``; shape (N, len(names))."""
    if not names:
        return np.ones((len(pts), 0), dtype=int)
    return np.stack([np.where(sides(n, pts) >= 0, 1, -1) for n in names], axis=1)


def clip_order(built: BuiltCase, names: list[str]) -> list[str]:
    """Younger / host faults first so later side functions are evaluated in their block."""
    order = [f.name for f in built.spec.fault_build_order()]
    return [n for n in order if n in names]


def _parents(built: BuiltCase, name: str) -> list:
    return [built.faults[n] for n in built.spec.fault(name).faulted_by]


def _parent_frame(built: BuiltCase, name: str, pts: np.ndarray, block: dict | None = None):
    """Points restored through the faults that displace fault ``name``."""
    parents = _parents(built, name)
    return restore(pts, parents, block=block) if parents else np.asarray(pts, dtype=float)


def own_displacement(built: BuiltCase, name: str, pts: np.ndarray) -> np.ndarray:
    """Forward displacement from fault ``name`` alone, ``q - restore_f(q)``.

    For a displaced fault, ``q`` is the point restored through its parents:
    the frame in which the series sees this fault. For translating parents
    (``constant`` profile) it equals the present-day displacement.
    """
    q = _parent_frame(built, name, pts)
    kw = {"restored_through": tuple(_parents(built, name))} if _parents(built, name) else {}
    return q - built.faults[name].apply_to_points(q, **kw)


def fault_displacement_sides(built: BuiltCase, name: str, pts: np.ndarray, block=None):
    """Forward displacement of each wall of one fault, from that fault alone.

    Returns (d_hanging_wall, d_footwall), each as :func:`own_displacement`
    with the point put on one side; ``block`` gives the sides of the parents.
    """
    fault = built.faults[name]
    block = dict(block or {})
    q = _parent_frame(built, name, pts, block=block or None)
    kw = {"restored_through": tuple(_parents(built, name))} if _parents(built, name) else {}
    out = []
    for s in (1, -1):
        r = fault.apply_to_points(q, block={**block, name: s}, **kw)
        out.append(q - r)
    return out[0], out[1]


# ---------------------------------------------------------------------------
# Legacy: the instance patch that the block API replaces. Kept only for the
# MMG (mmg_volume.py) and conforming (conforming.py) experiments, which are
# not converted yet; the generator does not use it. Not safe for threads.
# ---------------------------------------------------------------------------

EPS_GX = 1e-9


def force_map(built: BuiltCase, pattern: dict) -> dict:
    return {built.faults[n]: s for n, s in pattern.items()}


def forced_sides(sides: dict):
    """Deprecated: pass ``block=`` to LoopStructural instead (see the module doc)."""
    from contextlib import contextmanager

    @contextmanager
    def _ctx():
        patched = []
        try:
            for fault, s in sides.items():
                feat = fault[0]
                patched.append((feat, feat.__dict__.get("evaluate_value")))

                def wrapped(pos, *args, _feat=feat, _s=float(s), **kwargs):
                    v = np.asarray(type(_feat).evaluate_value(_feat, pos, *args, **kwargs),
                                   dtype=float)
                    out = v.copy()
                    m = ~np.isnan(v)
                    out[m] = _s * np.maximum(np.abs(v[m]), EPS_GX)
                    return out

                feat.evaluate_value = wrapped
            yield
        finally:
            for feat, previous in reversed(patched):
                if previous is None:
                    feat.__dict__.pop("evaluate_value", None)
                else:
                    feat.evaluate_value = previous

    return _ctx()
