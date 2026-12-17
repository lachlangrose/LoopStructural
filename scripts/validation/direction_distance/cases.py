"""Analytic test cases. All lengths are model units and ``lambda = 1``.

Each case gives the scalar field ``f0`` with its gradient, the unit direction
``t1`` in the layers, the start surface (the zero of ``sigma``, which increases
along ``t1``) and the true travel distance ``T1`` from the start surface.
"""

from __future__ import annotations

import numpy as np

from scripts.validation.fold_frame_coordinate1 import BOX, SimilarFold


def unit(vectors):
    """Unit vectors. Rows with zero length become NaN."""
    norm = np.linalg.norm(vectors, axis=1, keepdims=True)
    return np.divide(vectors, norm, out=np.full_like(vectors, np.nan), where=norm > 0)


def project(heading, normal):
    """Remove the part of ``heading`` along the unit ``normal``. Not normalised."""
    return heading - np.einsum("ij,ij->i", heading, normal)[:, None] * normal


class Case:
    """Base class. ``heading`` is a constant vector that points along ``t1``."""

    name = ""
    lo = hi = eval_lo = eval_hi = None
    cells = (24, 4, 24)
    heading = np.array([1.0, 0.0, 0.0])

    def f0(self, p):
        raise NotImplementedError

    def grad_f0(self, p):
        raise NotImplementedError

    def t1(self, p):
        raise NotImplementedError

    def distance(self, p):
        raise NotImplementedError

    def sigma(self, p):
        raise NotImplementedError

    def n0(self, p):
        return unit(self.grad_f0(p))

    def inside(self, p):
        return np.all((p >= self.lo - 1e-9) & (p <= self.hi + 1e-9), axis=1)

    def samples(self, n, seed=1):
        return np.random.default_rng(seed).uniform(self.eval_lo, self.eval_hi, (n, 3))

    def reaches_start(self, p, n=200):
        """True where the part of the streamline from the start surface to ``p`` is in the box."""
        raise NotImplementedError

    def start_points(self, n=200, seed=5):
        """Random points on the start surface, inside the box."""
        raise NotImplementedError


class Concentric(Case):
    """Concentric fold about the y axis: ``f0 = r``, ``T1 = r theta``, start at the hinge."""

    name = "concentric"
    lo, hi = np.array([-6.0, 0.0, 0.0]), np.array([6.0, 2.0, 6.0])
    eval_lo, eval_hi = np.array([-5.5, 0.4, 0.2]), np.array([5.5, 1.6, 5.8])
    cells = (48, 4, 24)

    def f0(self, p):
        return np.hypot(p[:, 0], p[:, 2])

    def grad_f0(self, p):
        r = self.f0(p)
        with np.errstate(invalid="ignore", divide="ignore"):
            return np.c_[p[:, 0] / r, np.zeros(len(p)), p[:, 2] / r]

    def t1(self, p):
        n = self.grad_f0(p)
        return np.c_[n[:, 2], np.zeros(len(p)), -n[:, 0]]

    def distance(self, p):
        return self.f0(p) * np.arctan2(p[:, 0], p[:, 2])

    def sigma(self, p):
        return p[:, 0]

    def reaches_start(self, p, n=200):
        return self.f0(p) <= self.hi[2]

    def start_points(self, n=200, seed=5):
        q = np.random.default_rng(seed).uniform(self.lo, self.hi, (n, 3))
        q[:, 0] = 0.0
        return q


class Similar(Case):
    """Similar fold ``z = f(x) + c``, ``T1 = s(x)``, start at the plane ``x = 6``."""

    name = "similar"
    lo, hi = BOX
    eval_lo, eval_hi = np.array([0.5, 0.4, -2.5]), np.array([11.5, 1.6, 2.5])
    cells = (48, 4, 24)
    start = 6.0

    def __init__(self):
        self.fold = SimilarFold()
        self._offset = np.interp(self.start, *self.fold._table)

    def f0(self, p):
        return p[:, 2] - self.fold.profile(p[:, 0])

    def grad_f0(self, p):
        return np.c_[-self.fold.slope(p[:, 0]), np.zeros(len(p)), np.ones(len(p))]

    def t1(self, p):
        return unit(np.c_[np.ones(len(p)), np.zeros(len(p)), self.fold.slope(p[:, 0])])

    def distance(self, p):
        return np.interp(p[:, 0], *self.fold._table) - self._offset

    def sigma(self, p):
        return p[:, 0] - self.start

    def reaches_start(self, p, n=200):
        x = np.linspace(p[:, 0], np.full(len(p), self.start), n)
        z = self.f0(p) + self.fold.profile(x)
        return np.all((z >= self.lo[2]) & (z <= self.hi[2]), axis=0)

    def start_points(self, n=200, seed=5):
        q = np.random.default_rng(seed).uniform(self.lo, self.hi, (n, 3))
        q[:, 0] = self.start
        return q


class Planar(Case):
    """The planar fault R2 of spec 005 in length units: ``f0 = x``, slip ``-z``."""

    name = "planar"
    lo, hi = np.full(3, -10.0), np.full(3, 10.0)
    eval_lo, eval_hi = np.full(3, -9.0), np.full(3, 9.0)
    cells = (16, 16, 16)
    heading = np.array([0.0, 0.0, -1.0])
    pitch = None

    def f0(self, p):
        return p[:, 0].copy()

    def grad_f0(self, p):
        return np.tile([1.0, 0.0, 0.0], (len(p), 1))

    def t1(self, p):
        return np.tile([0.0, 0.0, -1.0], (len(p), 1))

    def distance(self, p):
        return -p[:, 2]

    def distance2(self, p):
        return p[:, 1].copy()

    def sigma(self, p):
        return -p[:, 2]

    def reaches_start(self, p, n=200):
        return np.ones(len(p), dtype=bool)

    def start_points(self, n=200, seed=5):
        q = np.random.default_rng(seed).uniform(self.lo, self.hi, (n, 3))
        q[:, 2] = 0.0
        return q


class CurvedFault(Case):
    """Cylindrical (listric) fault with oblique slip: the slip lines are helices.

    The cylinder has the radius ``R`` and its axis is parallel to y through
    ``(-R, 0)``. ``f0 = r - R``. On each cylinder, with ``u = r theta`` as the dip
    distance, the slip direction is ``(cos a, sin a)`` in ``(u, y)``. The start
    surface is the surface of the lines of n0 through the line of ``t2`` through
    the centre: ``theta = -y tan(a) / R``. Then each streamline is straight in
    ``(u, y)`` and the distance is in closed form.
    """

    name = "curved"
    lo, hi = np.full(3, -10.0), np.full(3, 10.0)
    eval_lo, eval_hi = np.full(3, -9.0), np.full(3, 9.0)
    cells = (20, 20, 20)
    R = 15.0
    alpha = np.deg2rad(35.0)

    def polar(self, p):
        x, z = p[:, 0] + self.R, p[:, 2]
        return np.hypot(x, z), np.arctan2(z, x)

    @property
    def heading(self):
        return np.array([0.0, np.sin(self.alpha), np.cos(self.alpha)])

    def f0(self, p):
        return self.polar(p)[0] - self.R

    def grad_f0(self, p):
        _, th = self.polar(p)
        return np.c_[np.cos(th), np.zeros(len(p)), np.sin(th)]

    def t1(self, p):
        _, th = self.polar(p)
        c, s = np.cos(self.alpha), np.sin(self.alpha)
        return np.c_[-np.sin(th) * c, np.full(len(p), s), np.cos(th) * c]

    def sigma(self, p):
        _, th = self.polar(p)
        return self.R * th + p[:, 1] * np.tan(self.alpha)

    def distance(self, p):
        r, _ = self.polar(p)
        c, s = np.cos(self.alpha), np.sin(self.alpha)
        return self.sigma(p) * r / self.R / (c + r / self.R * np.tan(self.alpha) * s)

    def distance2(self, p):
        """Distance along ``t2 = n0 x t1`` from the streamline of t1 through the centre."""
        r, th = self.polar(p)
        c, s = np.cos(self.alpha), np.sin(self.alpha)
        return s * r * th - c * p[:, 1]

    def reaches_start(self, p, n=200):
        d = np.linspace(0.0, self.distance(p), n)
        r, th = self.polar(p)
        c, s = np.cos(self.alpha), np.sin(self.alpha)
        a = th - d * c / r
        y = p[:, 1] - d * s
        x, z = r * np.cos(a) - self.R, r * np.sin(a)
        ok = (np.abs(x) <= 10) & (np.abs(y) <= 10) & (np.abs(z) <= 10)
        return ok.all(axis=0)

    def start_points(self, n=200, seed=5):
        rng = np.random.default_rng(seed)
        y, r = rng.uniform(-10, 10, 4 * n), self.R + rng.uniform(-10, 10, 4 * n)
        th = -y * np.tan(self.alpha) / self.R
        q = np.c_[r * np.cos(th) - self.R, y, r * np.sin(th)]
        return q[self.inside(q)][:n]


CASES = (Concentric, Similar, Planar, CurvedFault)
