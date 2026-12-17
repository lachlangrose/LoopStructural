"""Three ways to compute a distance ``T`` with ``t . grad(T) = rate``.

* :func:`solve_least_squares`: option (a), rows on the FDI, P1 and P2 supports.
* :func:`trace` and :class:`TracedGrid`: option (b), streamlines back to the start.
* :func:`solve_upwind`: option (c), one-cell upwind steps on the grid nodes.

``t_fn`` takes N world points and returns N unit vectors, NaN where the direction
is not defined. ``sigma_fn`` is negative before the start surface, zero on it and
positive after it, in the sense of ``t``.
"""

from __future__ import annotations

import time

import numpy as np
from loop_common.supports import P2TetMesh, StructuredGrid, TetMesh
from loop_interpolation import FiniteDifferenceInterpolator, P1Interpolator, P2Interpolator
from loop_interpolation._quadrature import tet_quadrature_points
from scipy import sparse
from scipy.sparse.linalg import splu

REACHED, LEFT_BOX, TOO_LONG, NO_DIRECTION = 0, 1, 2, 3
STATUS = {REACHED: "reached", LEFT_BOX: "left the box", TOO_LONG: "too long", NO_DIRECTION: "no t"}


# ---------------------------------------------------------------- (a) least squares


def make_interpolator(kind, lo, hi, cells):
    """Interpolator of ``kind`` ("FDI", "P1" or "P2") on the box."""
    cells = np.asarray(cells, dtype=int)
    step = (np.asarray(hi) - np.asarray(lo)) / cells
    if kind == "FDI":
        support = StructuredGrid(origin=lo, nsteps_cells=cells, step_vector=step)
        return FiniteDifferenceInterpolator(support)
    if kind == "P1":
        return P1Interpolator(TetMesh(origin=lo, nsteps_cells=cells, step_vector=step))
    if kind == "P2":
        return P2Interpolator(P2TetMesh(origin=lo, nsteps=cells, step_vector=step))
    raise ValueError(kind)


def direction_points(interpolator, rule):
    """Sample points, elements and weights of a rule. FDI has only the cell centres."""
    support = interpolator.support
    if isinstance(interpolator, FiniteDifferenceInterpolator):
        points = support.barycentre
        return points, None, np.ones(len(points))
    return tet_quadrature_points(support.nodes, support.elements, rule)


def add_distance_rows(interpolator, t_fn, rule="centroid", w=1.0, rate=1.0, name="distance"):
    """Add the rows ``t . grad(T) = rate``. Returns the number of points with no ``t``.

    ``add_gradient_orthogonal_constraints`` of FDI scales the target by the length of
    the vector, P1 does not, and P1 multiplies the weight by the element volume. With
    unit vectors and the direct assembly for P1 and P2, the three supports agree.
    """
    points, tets, q = direction_points(interpolator, rule)
    t = t_fn(points)
    ok = np.isfinite(t).all(axis=1)
    if tets is None:
        interpolator.add_gradient_orthogonal_constraints(
            points[ok], t[ok].copy(), w=w, b=rate, name=name
        )
    else:
        dn, _, inside = interpolator.support.evaluate_shape_derivatives(
            points[ok], elements=tets[ok]
        )
        rows = np.einsum("ij,ijk->ik", t[ok][inside], dn[inside])
        interpolator.add_constraints_to_least_squares(
            rows,
            np.full(len(rows), float(rate)),
            interpolator.support.elements[tets[ok][inside]],
            w=w * np.sqrt(q[ok][inside]),
            name=name,
        )
    return int((~ok).sum())


def solve_direct(interpolator):
    """Solve the least-squares system with a sparse LU, so no solver error is in the results."""
    a, b = interpolator.build_matrix()
    a = a.tocsr()
    n = (a.T @ a).tocsc()
    n = n + sparse.identity(n.shape[0], format="csc") * (1e-12 * abs(n.diagonal()).max())
    interpolator.c = splu(n, permc_spec="MMD_AT_PLUS_A", options={"SymmetricMode": True}).solve(
        a.T @ b
    )
    interpolator.up_to_date = True


def solve_least_squares(
    kind,
    lo,
    hi,
    cells,
    t_fn,
    values,
    rule="centroid",
    w=1.0,
    regularisation=None,
    rate=1.0,
    solver="direct",
):
    """Option (a). ``values`` are rows ``[x, y, z, T]`` or ``[x, y, z, T, w]``.

    Points on the start surface go in as values with ``T = 0``. Returns the
    interpolator with the attributes ``seconds`` (setup and solve) and ``n_no_direction``.
    """
    started = time.perf_counter()
    interpolator = make_interpolator(kind, lo, hi, cells)
    values = np.asarray(values, dtype=float)
    if values.shape[1] == 4:
        values = np.c_[values, np.ones(len(values))]
    interpolator.set_value_constraints(values)
    options = {} if regularisation is None else {"regularisation": regularisation}
    interpolator.setup_interpolator(**options)
    interpolator.n_no_direction = add_distance_rows(interpolator, t_fn, rule, w, rate)
    if solver == "direct":
        solve_direct(interpolator)
    else:
        interpolator.solve_system("cg", solver_kwargs={"maxiter": 20000, "rtol": 1e-8})
    interpolator.seconds = time.perf_counter() - started
    return interpolator


# ---------------------------------------------------------------- (b) streamlines


def trace(points, t_fn, sigma_fn, lo, hi, step, max_length=100.0, euler=False, margin=0.0):
    """Option (b): signed path length from the start surface to each point.

    A point with ``sigma > 0`` goes back along ``-t``, else along ``+t``. Runge-Kutta 4
    steps of the length ``step``, or Euler steps. The last step stops on the start
    surface (linear in sigma). A streamline may leave the box by ``margin``. Without it,
    the nodes on a face that is parallel to the flow are lost for a small error in t.

    Returns
    -------
    distance, status, foot
        ``distance`` is NaN where ``status`` is not ``REACHED``. ``foot`` is the last
        point of each streamline, on the start surface if it was reached.
    """
    x = np.array(points, dtype=float)
    n = len(x)
    s = sigma_fn(x)
    sense = -np.sign(s)
    length = np.zeros(n)
    distance = np.full(n, np.nan)
    status = np.full(n, TOO_LONG)
    distance[s == 0] = 0.0
    status[s == 0] = REACHED
    active = np.flatnonzero(s != 0)
    for _ in range(int(np.ceil(max_length / step))):
        if len(active) == 0:
            break
        p, d = x[active], sense[active, None] * step
        k1 = t_fn(p)
        if euler:
            new = p + d * k1
        else:
            k2 = t_fn(p + d / 2 * k1)
            k3 = t_fn(p + d / 2 * k2)
            k4 = t_fn(p + d * k3)
            new = p + d / 6 * (k1 + 2 * k2 + 2 * k3 + k4)
        bad = ~np.isfinite(new).all(axis=1)
        new[bad] = p[bad]
        s_new = sigma_fn(new)
        cross = ~bad & (np.sign(s_new) != np.sign(s[active]))
        part = np.where(cross, s[active] / np.where(cross, s[active] - s_new, 1.0), 1.0)
        end = p + part[:, None] * (new - p)
        out = ~np.all((end >= lo - margin - 1e-9) & (end <= hi + margin + 1e-9), axis=1)
        length[active] += part * step
        x[active], s[active] = end, s_new
        done = cross & ~out
        distance[active[done]] = -sense[active[done]] * length[active[done]]
        status[active[done]] = REACHED
        status[active[out]] = LEFT_BOX
        status[active[bad]] = NO_DIRECTION
        active = active[~(cross | out | bad)]
    return distance, status, x


class GridField:
    """Trilinear field on the nodes of a StructuredGrid, NaN where a corner is NaN."""

    def __init__(self, grid, nodal):
        self.support, self.nodal = grid, nodal

    def evaluate_value(self, points):
        return self.support.evaluate_value(np.asarray(points), self.nodal)

    def evaluate_gradient(self, points):
        return self.support.evaluate_gradient(np.asarray(points), self.nodal)


def make_grid(lo, hi, cells):
    cells = np.asarray(cells, dtype=int)
    step = (np.asarray(hi) - np.asarray(lo)) / cells
    return StructuredGrid(origin=lo, nsteps_cells=cells, step_vector=step)


def solve_traced_grid(lo, hi, cells, t_fn, sigma_fn, step=None, max_length=100.0, margin=None):
    """Option (b) on the nodes of a grid, then trilinear interpolation.

    ``margin`` is half a cell if None, see :func:`trace`.
    """
    started = time.perf_counter()
    grid = make_grid(lo, hi, cells)
    step = 0.5 * float(np.min(grid.step_vector)) if step is None else step
    margin = 0.5 * np.asarray(grid.step_vector) if margin is None else margin
    nodal, status, _ = trace(grid.nodes, t_fn, sigma_fn, lo, hi, step, max_length, margin=margin)
    field = GridField(grid, nodal)
    field.status = status
    field.seconds = time.perf_counter() - started
    return field


# ---------------------------------------------------------------- (c) upwind


def solve_upwind(lo, hi, cells, t_fn, sigma_fn, threshold=0.5, max_sweeps=2000, slide=0.1):
    """Option (c): ``T(x) = T(e) + |x - e|`` with ``e`` the upwind point on a cell face.

    Each node goes one step against the flow (along it before the start surface)
    to the first face of its cell. ``T(e)`` is bilinear in the 4 nodes of that face.
    A node is valid if the face corners with at least ``threshold`` of the weight are
    valid. Only these corners are used. A node whose information comes from the
    boundary of the box or from a loop never becomes valid, and T is NaN there. The
    sweeps are Jacobi sweeps. A compiled version would visit the nodes in the order
    of the flow one time. A node on a face of the box with a small outward component
    of the direction (less than ``slide``) moves along the face.
    """
    started = time.perf_counter()
    grid = make_grid(lo, hi, cells)
    nodes, h, shape = grid.nodes, np.asarray(grid.step_vector, float), np.asarray(grid.nsteps)
    n = len(nodes)
    sigma = sigma_fn(nodes)
    sense = -np.sign(sigma)
    direction = sense[:, None] * t_fn(nodes)
    bad = ~np.isfinite(direction).all(axis=1)
    direction[bad] = 0.0
    outward = ((nodes <= lo + 1e-9) & (direction < 0)) | ((nodes >= hi - 1e-9) & (direction > 0))
    direction[outward & (np.abs(direction) < slide)] = 0.0
    with np.errstate(divide="ignore"):
        length = np.min(h / np.abs(direction), axis=1)
    length[~np.isfinite(length)] = 0.0
    end = nodes + length[:, None] * direction
    sigma_end = sigma_fn(end)
    source = (sigma == 0) | ((np.sign(sigma_end) != np.sign(sigma)) & ~bad & (length > 0))
    part = np.ones(n)
    crossing = source & (sigma != 0)
    part[crossing] = sigma[crossing] / (sigma[crossing] - sigma_end[crossing])
    inside = np.all((end >= lo - 1e-9) & (end <= hi + 1e-9), axis=1)
    d = np.where(sigma == 0, 0.0, -sense * part * length)
    flow = ~source & inside & ~bad & (length > 0)
    local = np.clip((end[flow] - lo) / h, 0, shape - 1)
    local = np.where(np.abs(local - np.round(local)) < 1e-9, np.round(local), local)
    cell = np.minimum(np.floor(local).astype(int), shape - 2)
    frac = local - cell
    rows, cols, data = [], [], []
    ids = np.flatnonzero(flow)
    for corner in np.ndindex(2, 2, 2):
        w = np.prod(np.where(corner, frac, 1 - frac), axis=1)
        idx = cell + np.array(corner)
        rows.append(ids)
        cols.append(idx[:, 0] + shape[0] * (idx[:, 1] + shape[1] * idx[:, 2]))
        data.append(w)
    weights = np.concatenate(data)
    keep = weights > 0
    matrix = sparse.csr_matrix(
        (weights[keep], (np.concatenate(rows)[keep], np.concatenate(cols)[keep])), shape=(n, n)
    )
    d = np.where(source | flow, d, 0.0)
    value, valid = np.where(source, d, 0.0), source.astype(float)
    for sweep in range(max_sweeps):
        weight = matrix @ valid
        new_valid = (source | (weight >= threshold)).astype(float)
        new_value = np.where(source, d, 0.0)
        use = ~source & (new_valid > 0)
        new_value[use] = d[use] + (matrix @ (valid * value))[use] / weight[use]
        change = np.abs(new_value - value).max() + np.abs(new_valid - valid).max()
        value, valid = new_value, new_valid
        if change < 1e-12:
            break
    nodal = np.where(valid > 0, value, np.nan)
    field = GridField(grid, nodal)
    field.sweeps = sweep + 1
    field.seconds = time.perf_counter() - started
    return field


# ---------------------------------------------------------------- metrics


def metrics(case, evaluate, n=4000, seed=1, h=0.05, t_fn=None):
    """Compare ``evaluate(points) -> T`` with the truth of the case.

    ``t_fn`` is the direction that the distance uses (the truth if None).

    Returns
    -------
    dict
        r
            Pearson correlation of T and the true distance.
        nrmse
            rmse of ``k T`` against the true distance, divided by the standard
            deviation of the true distance. ``k`` is the one fitted constant. No offset.
        k
            the fitted constant.
        rate_cv
            coefficient of variation of dT/ds along the streamlines of t.
        rate_bad
            part of the points where dT/ds is outside 0.8 to 1.25 of its median.
        lost
            part of the points with no T, although their streamline reaches the start.
        false
            part of the points with a T, although their streamline does not reach it.
        nrmse_out
            as ``nrmse``, for the points of ``false`` with the same ``k``. The truth is the
            closed form, which continues outside the box.
    """
    p = case.samples(n, seed)
    reach = case.reaches_start(p)
    value = evaluate(p)
    has = np.isfinite(value)
    ok = reach & has
    out_of = ~reach & has
    truth = case.distance(p[ok])
    v = value[ok]
    out = {"lost": float(np.mean(reach & ~has)), "false": float(np.mean(~reach & has))}
    if ok.sum() < 10:
        return {
            **out,
            "r": np.nan,
            "nrmse": np.nan,
            "k": np.nan,
            "rate_cv": np.nan,
            "rate_bad": np.nan,
            "nrmse_out": np.nan,
        }
    k = float(v @ truth / (v @ v))
    t = (t_fn or case.t1)(p[ok])
    rate = (evaluate(p[ok] + h * t) - evaluate(p[ok] - h * t)) / (2 * h)
    rate = rate[np.isfinite(rate)]
    ratio = rate / np.median(rate)
    return {
        **out,
        "r": float(np.corrcoef(v, truth)[0, 1]),
        "nrmse": float(np.sqrt(np.mean((k * v - truth) ** 2)) / truth.std()),
        "k": k,
        "rate_cv": float(rate.std() / abs(rate.mean())),
        "rate_bad": float(np.mean((ratio < 0.8) | (ratio > 1.25))),
        "nrmse_out": (
            float(np.sqrt(np.mean((k * value[out_of] - case.distance(p[out_of])) ** 2)))
            / truth.std()
            if out_of.sum() > 10
            else np.nan
        ),
    }
