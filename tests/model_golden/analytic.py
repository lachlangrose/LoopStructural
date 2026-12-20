"""Analytic models of the golden-model suite.

Each model has exact, noise-free data from a known geometry. The checks
compare the built model with that geometry, not with LoopStructural.
"""

from __future__ import annotations

import itertools
import math
from typing import Callable, Dict, List, NamedTuple, Tuple

import numpy as np
import pandas as pd

from LoopStructural import GeologicalModel
from LoopStructural.modelling.features.fault._fault_function import (
    Composite,
    FaultDisplacement,
    Ones,
    Zeros,
    smooth_peak,
)
from LoopStructural.utils.regions import NegativeRegion, PositiveRegion, RegionEverywhere

BOX_ORIGIN: Tuple[float, float, float] = (0.0, 0.0, 0.0)
BOX_MAXIMUM: Tuple[float, float, float] = (1000.0, 1000.0, 500.0)

_GRID = (100, 100, 50)  # same as measures.GRID_CELLS
_XY = [100.0, 300.0, 500.0, 700.0, 900.0]
_SIN60 = math.sin(math.radians(60))
_COS60 = math.cos(math.radians(60))
_THROW = 100.0 * _SIN60


class AnalyticCheck(NamedTuple):
    """Result of one analytic check."""

    name: str
    error: float
    tolerance: float


def _value_rows(feature: str, points, values, coord=None) -> List[dict]:
    """Return value rows (``X, Y, Z, val``) for one feature."""
    rows = []
    for p, v in zip(points, values):
        row = {"X": p[0], "Y": p[1], "Z": p[2], "val": v, "feature_name": feature}
        if coord is not None:
            row["coord"] = coord
        rows.append(row)
    return rows


def _normal_rows(feature: str, points, normal, coord=None) -> List[dict]:
    """Return normal rows (``nx, ny, nz``) for one feature."""
    rows = []
    for p in points:
        n = normal(p) if callable(normal) else normal
        row = {
            "X": p[0],
            "Y": p[1],
            "Z": p[2],
            "nx": n[0],
            "ny": n[1],
            "nz": n[2],
            "feature_name": feature,
        }
        if coord is not None:
            row["coord"] = coord
        rows.append(row)
    return rows


def _frame(rows: List[dict]) -> pd.DataFrame:
    """Return the data frame with the standard columns."""
    return pd.DataFrame(rows)


def _new_model(rows: List[dict]) -> GeologicalModel:
    """Return a model with the box and the data."""
    model = GeologicalModel(BOX_ORIGIN, BOX_MAXIMUM)
    model.data = _frame(rows)
    return model


def _plane_points(normal, centre, value: float, xs=_XY, ys=_XY) -> List[tuple]:
    """Return points on ``normal . (p - c) = value`` that are inside the box."""
    points = []
    for x, y in itertools.product(xs, ys):
        z = (
            centre[2]
            + (value - normal[0] * (x - centre[0]) - normal[1] * (y - centre[1])) / normal[2]
        )
        if 20.0 <= z <= BOX_MAXIMUM[2] - 20.0:
            points.append((x, y, z))
    return points


def _dip_normal(dip: float, direction: float) -> Tuple[float, float, float]:
    """Return the unit normal of a plane from dip and dip direction (degrees)."""
    d, a = math.radians(dip), math.radians(direction)
    return (math.sin(d) * math.sin(a), math.sin(d) * math.cos(a), math.cos(d))


def _plane_rows(feature, normal, centre, values, normal_z=None) -> List[dict]:
    """Return value rows on planes and five normal rows for a plane."""
    rows = []
    for v in values:
        pts = _plane_points(normal, centre, v)
        rows += _value_rows(feature, pts, [v] * len(pts))
    zero = _plane_points(normal, centre, 0.0)
    rows += _normal_rows(feature, zero[:: max(1, len(zero) // 5)][:5], normal)
    return rows


def _flat_layers() -> GeologicalModel:
    rows = []
    for z in (100.0, 200.0, 300.0, 400.0):
        pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
        rows += _value_rows("strati", pts, [z] * len(pts))
    pts = [(x, 500.0, 250.0) for x in _XY]
    rows += _normal_rows("strati", pts, (0.0, 0.0, 1.0))
    model = _new_model(rows)
    model.create_and_add_foliation("strati")
    column = model.stratigraphic_column
    column.clear(basement=False)
    for i in range(5):
        column.add_unit(f"unit_{i}", thickness=100.0 if i < 4 else np.inf, id=i)
    column.group_mapping["Group_0"] = "strati"
    return model


_DIP_NORMAL = _dip_normal(30.0, 120.0)
_DIP_CENTRE = (500.0, 500.0, 250.0)


def _dipping_plane() -> GeologicalModel:
    rows = _plane_rows("strati", _DIP_NORMAL, _DIP_CENTRE, (-100.0, 0.0, 100.0))
    model = _new_model(rows)
    model.create_and_add_foliation("strati")
    return model


_FAULT_NORMAL = (_SIN60, 0.0, _COS60)
_FAULT_CENTRE = (500.0, 500.0, 250.0)


def _side(p) -> float:
    """Return the signed distance of a point from the fault plane."""
    return sum(n * (a - c) for n, a, c in zip(_FAULT_NORMAL, p, _FAULT_CENTRE))


def _fault_rows(hanging_wall, shift) -> List[dict]:
    """Return the fault and ``strati`` data; ``hanging_wall(y)`` tells where the horizons exist, ``shift`` is their drop."""
    rows = []
    plane = [
        (500.0 - (_COS60 / _SIN60) * (z - 250.0), y, z)
        for y, z in itertools.product(_XY, (100.0, 175.0, 250.0, 325.0, 400.0))
    ]
    rows += _value_rows("fault", plane, [0.0] * len(plane))
    rows += _normal_rows("fault", plane[::5], _FAULT_NORMAL)
    for z0 in (150.0, 250.0, 350.0):
        foot = [
            (x, y, z0)
            for x, y in itertools.product([100.0, 200.0, 300.0, 400.0], _XY)
            if _side((x, y, z0)) <= -50.0
        ]
        rows += _value_rows("strati", foot, [z0] * len(foot))
        zh = z0 - shift
        hang = [
            (x, y, zh)
            for x, y in itertools.product([600.0, 700.0, 800.0, 900.0], _XY)
            if _side((x, y, zh)) >= 50.0 and hanging_wall(y)
        ]
        rows += _value_rows("strati", hang, [z0] * len(hang))
    rows += _normal_rows(
        "strati",
        [(x, y, 250.0) for x, y in itertools.product([200.0, 800.0], [100.0, 900.0])],
        (0.0, 0.0, 1.0),
    )
    return rows


def _fault_model(major_axis: float, gz, hanging_wall, shift) -> GeologicalModel:
    model = _new_model(_fault_rows(hanging_wall, shift))
    profile = FaultDisplacement(gx=Composite(Ones(), Zeros()), gy=Ones(), gz=gz, scale=1.0)
    fault = model.create_and_add_fault(
        "fault",
        100.0,
        fault_center=_FAULT_CENTRE,
        fault_normal_vector=_FAULT_NORMAL,
        fault_slip_vector=(0.5, 0.0, -_SIN60),
        major_axis=major_axis,
        minor_axis=1000.0,
        intermediate_axis=2000.0,
        faultfunction=profile,
    )
    model.create_and_add_foliation("strati", faults=[fault])
    return model


def _fault_throw() -> GeologicalModel:
    return _fault_model(2000.0, Ones(), lambda y: True, _THROW)


def _fault_tip() -> GeologicalModel:
    return _fault_model(300.0, smooth_peak, lambda y: abs(y - 500.0) >= 350.0, 0.0)


_UPPER_LEVEL = 300.0
_LOWER_NORMAL = _dip_normal(20.0, 90.0)
_LOWER_CENTRE = (500.0, 500.0, 150.0)
_LOWER_BASE = 1000.0  # keeps the field values of the lower group inside its units


def _erosional_unconformity() -> GeologicalModel:
    rows = []
    for z in (350.0, 400.0, 450.0):
        pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
        rows += _value_rows("upper", pts, [z] * len(pts))
    rows += _normal_rows("upper", [(x, 500.0, 400.0) for x in _XY], (0.0, 0.0, 1.0))
    for v in (-100.0, -50.0, 0.0):
        pts = [p for p in _plane_points(_LOWER_NORMAL, _LOWER_CENTRE, v) if p[2] <= 280.0]
        rows += _value_rows("lower", pts, [v + _LOWER_BASE] * len(pts))
    rows += _normal_rows(
        "lower",
        [(x, 500.0, _LOWER_CENTRE[2] - math.tan(math.radians(20)) * (x - 500.0)) for x in _XY],
        _LOWER_NORMAL,
    )
    model = _new_model(rows)
    upper = model.create_and_add_foliation("upper")
    model.add_unconformity(upper, _UPPER_LEVEL)
    model.create_and_add_foliation("lower")
    column = model.stratigraphic_column
    column.clear(basement=False)
    column.add_unit("lower_0", thickness=_LOWER_BASE, id=0)
    column.add_unit("lower_1", thickness=np.inf, id=1)
    column.add_unconformity(name="upper_unconformity")
    column.add_unit("upper_0", thickness=100.0, id=2)
    column.add_unit("upper_1", thickness=np.inf, id=3)
    column.group_mapping["Group_0"] = "upper"
    column.group_mapping["Group_1"] = "lower"
    return model


_ONLAP_LEVEL = 200.0


def _onlap_unconformity() -> GeologicalModel:
    rows = []
    for z in (50.0, 100.0, 150.0):
        pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
        rows += _value_rows("lower", pts, [z] * len(pts))
    rows += _normal_rows("lower", [(x, 500.0, 100.0) for x in _XY], (0.0, 0.0, 1.0))
    for z in (250.0, 300.0, 350.0):
        pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
        rows += _value_rows("upper", pts, [z - _ONLAP_LEVEL] * len(pts))
    rows += _normal_rows("upper", [(x, 500.0, 300.0) for x in _XY], (0.0, 0.0, 1.0))
    model = _new_model(rows)
    model.create_and_add_foliation("upper")
    lower = model.create_and_add_foliation("lower")
    model.add_onlap_unconformity(lower, _ONLAP_LEVEL)
    column = model.stratigraphic_column
    column.clear(basement=False)
    column.add_unit("lower_0", thickness=100.0, id=0)
    column.add_unit("lower_1", thickness=100.0, id=1)
    column.add_unconformity(name="upper_unconformity")
    column.add_unit("upper_0", thickness=100.0, id=2)
    column.add_unit("upper_1", thickness=np.inf, id=3)
    column.group_mapping["Group_0"] = "upper"
    column.group_mapping["Group_1"] = "lower"
    return model


_AMP = 50.0
_WL = 500.0
_K = 2.0 * math.pi / _WL
_FOLD_Z0 = (150.0, 250.0, 350.0)


def _fold() -> GeologicalModel:
    # The axis sign (0, -1, 0) makes the fold normal point up: (0, -1, 0) x (1, 0, 0) = (0, 0, 1).
    # With (0, 1, 0) the model has the fold upside down.
    xs = [float(x) for x in range(100, 1000, 100)]
    ys = [100.0, 300.0, 500.0, 700.0, 900.0]
    rows = []
    frame = [(x, y, 250.0) for x, y in itertools.product(xs, ys)]
    rows += _value_rows("s1", frame, [p[0] - 500.0 for p in frame], coord=0)
    rows += _normal_rows("s1", frame[::9], (1.0, 0.0, 0.0), coord=0)
    rows += _normal_rows("s1", frame[::9], (0.0, 1.0, 0.0), coord=1)
    for z0 in _FOLD_Z0:
        pts = [(x, y, z0 + _AMP * math.sin(_K * x)) for x, y in itertools.product(xs, ys)]
        rows += _value_rows("s0", pts, [z0 - 250.0] * len(pts))

    def normal(p):
        n = np.array([-_AMP * _K * math.cos(_K * p[0]), 0.0, 1.0])
        return tuple(n / np.linalg.norm(n))

    pts = [(x, y, 250.0 + _AMP * math.sin(_K * x)) for x, y in itertools.product(xs, ys)]
    rows += _normal_rows("s0", pts, normal)
    model = _new_model(rows)
    frame_feature = model.create_and_add_fold_frame("s1")
    model.create_and_add_folded_foliation(
        "s0",
        fold_frame=frame_feature,
        fold_axis=[0.0, -1.0, 0.0],
        limb_wl=_WL,
        limb_calculate_wavelength=False,
        nelements=20000,
    )
    return model


_P0 = (500.0, 380.0, 250.0)
_STRIKE = (0.5, math.sqrt(3.0) / 2.0, 0.0)
_SPLAY_NORMAL = (math.sqrt(3.0) / 2.0, -0.5, 0.0)


# Converged solves: an early-stopped cg differs between engines (spec 010 T018).
_TIGHT = {"tol": 1e-10, "solver_kwargs": {"rtol": 1e-12}}


def _fault_splay() -> GeologicalModel:
    rows = []
    host = [(500.0, y, z) for y, z in itertools.product(_XY, (100.0, 175.0, 250.0, 325.0, 400.0))]
    rows += _value_rows("fault_a", host, [0.0] * len(host))
    rows += _normal_rows("fault_a", host[::5], (1.0, 0.0, 0.0))
    splay = [
        tuple(p + t * s + dz * u for p, s, u in zip(_P0, _STRIKE, (0.0, 0.0, 1.0)))
        for t, dz in itertools.product(range(75, 700, 75), (-150.0, -75.0, 0.0, 75.0, 150.0))
    ]
    rows += _value_rows("fault_b", splay, [0.0] * len(splay))
    rows += _normal_rows("fault_b", splay, _SPLAY_NORMAL)
    for z0 in (150.0, 250.0, 350.0):
        pts = [(x, y, z0) for x, y in itertools.product([50.0, 150.0, 250.0, 350.0, 450.0], _XY)]
        # The value is z + 100, so the level 0 of the column lies outside the box.
        rows += _value_rows("strati", pts, [z0 + 100.0] * len(pts))
    model = _new_model(rows)
    fault_a = model.create_and_add_fault(
        "fault_a",
        50.0,
        fault_center=_FAULT_CENTRE,
        fault_normal_vector=(1.0, 0.0, 0.0),
        fault_slip_vector=(0.0, 0.0, -1.0),
        major_axis=1000.0,
        minor_axis=400.0,
        intermediate_axis=1000.0,
        **_TIGHT,
    )
    fault_b = model.create_and_add_fault(
        "fault_b",
        20.0,
        fault_center=tuple(p + 400.0 * s for p, s in zip(_P0, _STRIKE)),
        fault_normal_vector=_SPLAY_NORMAL,
        fault_slip_vector=(0.0, 0.0, -1.0),
        major_axis=800.0,
        nelements=10000,
        minor_axis=200.0,
        intermediate_axis=1000.0,
        **_TIGHT,
    )
    fault_b.splay["fault_a"] = fault_b.builder.add_splay(fault_a)
    model.create_and_add_foliation("strati", **_TIGHT)
    column = model.stratigraphic_column
    column.clear(basement=False)
    for i, t in enumerate((250.0, 100.0, 100.0, np.inf)):
        column.add_unit(f"unit_{i}", thickness=t, id=i)
    column.group_mapping["Group_0"] = "strati"
    return model


_ABUT_ZS = (100.0, 175.0, 250.0, 325.0, 400.0)


def _abutting_fault() -> GeologicalModel:
    rows = []
    host = [(500.0, y, z) for y, z in itertools.product(_XY, _ABUT_ZS)]
    rows += _value_rows("fault_b", host, [0.0] * len(host))
    rows += _normal_rows("fault_b", host[::5], (1.0, 0.0, 0.0))
    abutting = [(x, 600.0, z) for x, z in itertools.product((600.0, 750.0, 900.0), _ABUT_ZS)]
    rows += _value_rows("fault_a", abutting, [0.0] * len(abutting))
    rows += _normal_rows("fault_a", abutting[::5], (0.0, 1.0, 0.0))
    for z0 in (150.0, 250.0, 350.0):
        pts = [(x, y, z0) for x, y in itertools.product([100.0, 300.0], _XY)]
        pts += [(x, y, z0) for x, y in itertools.product([700.0, 900.0], [100.0, 300.0])]
        rows += _value_rows("strati", pts, [z0] * len(pts))
    rows += _normal_rows(
        "strati",
        [(x, y, 250.0) for x, y in itertools.product([200.0, 800.0], [100.0, 900.0])],
        (0.0, 0.0, 1.0),
    )
    model = _new_model(rows)
    model.create_and_add_fault(
        "fault_b",
        0.0,
        fault_center=(500.0, 500.0, 250.0),
        fault_normal_vector=(1.0, 0.0, 0.0),
        fault_slip_vector=(0.0, 0.0, -1.0),
        major_axis=400.0,
        minor_axis=100.0,
        intermediate_axis=300.0,
    )
    profile = FaultDisplacement(gx=Composite(Ones(), Zeros()), gy=Ones(), gz=Ones(), scale=1.0)
    model.create_and_add_fault(
        "fault_a",
        60.0,
        fault_center=(750.0, 600.0, 250.0),
        fault_normal_vector=(0.0, 1.0, 0.0),
        fault_slip_vector=(0.0, 0.0, -1.0),
        major_axis=1200.0,
        minor_axis=300.0,
        intermediate_axis=1000.0,
        faultfunction=profile,
    )
    model["fault_a"].add_abutting_fault(model["fault_b"], positive=True)
    model.create_and_add_foliation("strati", faults=[model["fault_a"]])
    return model


_DOMAIN_X = 500.0


def _domain_fault() -> GeologicalModel:
    rows = []
    plane = [
        (_DOMAIN_X, y, z) for y, z in itertools.product(_XY, (100.0, 175.0, 250.0, 325.0, 400.0))
    ]
    rows += _value_rows("dfault", plane, [0.0] * len(plane))
    rows += _normal_rows("dfault", plane[::5], (1.0, 0.0, 0.0))
    for name, levels in (("older", (100.0, 200.0, 300.0)), ("younger", (150.0, 250.0, 350.0))):
        for z in levels:
            pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
            rows += _value_rows(name, pts, [z] * len(pts))
        rows += _normal_rows(name, [(x, 500.0, 250.0) for x in _XY], (0.0, 0.0, 1.0))
    model = _new_model(rows)
    # A domain fault reads the model table as it is, so it needs all columns.
    model.data = model.prepare_data(model.data)
    model.create_and_add_foliation("older")
    model.create_and_add_domain_fault("dfault")
    model.create_and_add_foliation("younger")
    # Two groups with two units each, so the unit ids differ on the two sides of the fault.
    column = model.stratigraphic_column
    column.clear(basement=False)
    column.add_unit("older_0", thickness=150.0, id=0)
    column.add_unit("older_1", thickness=np.inf, id=1)
    column.add_unconformity(name="domain_unconformity")
    column.add_unit("younger_0", thickness=350.0, id=2)
    column.add_unit("younger_1", thickness=np.inf, id=3)
    column.group_mapping["Group_0"] = "younger"
    column.group_mapping["Group_1"] = "older"
    return model


_UP = np.array([0.0, 0.0, 1.0])
_MID = np.array([500.0, 500.0, 250.0])


def _regions() -> GeologicalModel:
    rows = []
    # The source dips along x (value z - 250 - 0.2 (x - 500)): the entry of "top" with no
    # point and no vector needs a horizontal gradient (spec 026, FR-009).
    for z in (100.0, 250.0, 400.0):
        pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
        rows += _value_rows("source", pts, [z - 250.0 - 0.2 * (x - 500.0) for x, _, _ in pts])
    tilt = 1.0 / (1.0 + 0.2**2) ** 0.5
    rows += _normal_rows("source", [(x, 500.0, 250.0) for x in _XY], (-0.2 * tilt, 0.0, tilt))
    for name, levels in (("upper", (300.0, 350.0, 400.0)), ("top", (320.0, 370.0, 420.0))):
        for z in levels:
            pts = [(x, y, z) for x, y in itertools.product(_XY, _XY)]
            rows += _value_rows(name, pts, [z] * len(pts))
        rows += _normal_rows(name, [(x, 500.0, 250.0) for x in _XY], (0.0, 0.0, 1.0))
    plane = [
        (_DOMAIN_X, y, z) for y, z in itertools.product(_XY, (100.0, 175.0, 250.0, 325.0, 400.0))
    ]
    rows += _value_rows("fault", plane, [0.0] * len(plane))
    rows += _normal_rows("fault", plane[::5], (1.0, 0.0, 0.0))
    pts = [(x, y, 200.0) for x, y in itertools.product(_XY, _XY)]
    rows += _value_rows("free", pts, [200.0] * len(pts))
    rows += _normal_rows("free", [(x, 500.0, 200.0) for x in _XY], (0.0, 0.0, 1.0))
    model = _new_model(rows)
    source = model.create_and_add_foliation("source")
    free = model.create_and_add_foliation("free")
    free.add_region(RegionEverywhere())
    upper = model.create_and_add_foliation("upper")
    upper.add_region(PositiveRegion(source, vector=_UP, point=_MID))
    top = model.create_and_add_foliation("top")
    top.add_region(PositiveRegion(source))
    fault = model.create_and_add_fault(
        "fault",
        50.0,
        fault_center=_FAULT_CENTRE,
        fault_normal_vector=(1.0, 0.0, 0.0),
        fault_slip_vector=(0.0, 0.0, -1.0),
        major_axis=1000.0,
        minor_axis=400.0,
        intermediate_axis=1000.0,
    )
    fault.add_region(NegativeRegion(source, vector=_UP, point=_MID))
    return model


MODELS: Dict[str, Callable[[], object]] = {
    "flat_layers": _flat_layers,
    "dipping_plane": _dipping_plane,
    "fault_throw": _fault_throw,
    "fault_tip": _fault_tip,
    "erosional_unconformity": _erosional_unconformity,
    "onlap_unconformity": _onlap_unconformity,
    "fold": _fold,
    "fault_splay": _fault_splay,
    "abutting_fault": _abutting_fault,
    "domain_fault": _domain_fault,
    "regions": _regions,
}


def make_model(name: str):
    """Return the model of an analytic case, not built.

    Parameters
    ----------
    name : str
        Case name without the ``an_`` prefix.
    """
    return MODELS[name]()


def horizon_depth(model, feature: str, value: float, x: float, y: float) -> float:
    """Return the depth where a feature has a value, or ``nan``.

    The feature is evaluated at 201 points from ``z = 0`` to the top of the
    box. The first sign change of ``f - value`` gets a bisection to 1e-6.
    """
    feat = model[feature]
    z = np.linspace(BOX_ORIGIN[2], BOX_MAXIMUM[2], 201)

    def g(zz):
        pts = np.column_stack([np.full(len(zz), x), np.full(len(zz), y), zz])
        return np.asarray(feat.evaluate_value(pts), dtype=float) - value

    f = g(z)
    for i in range(len(z) - 1):
        if np.isnan(f[i]) or np.isnan(f[i + 1]):
            continue
        if f[i] == 0.0:
            return float(z[i])
        if f[i] * f[i + 1] < 0.0:
            lo, hi, flo = z[i], z[i + 1], f[i]
            while hi - lo > 1e-6:
                mid = 0.5 * (lo + hi)
                fm = g(np.array([mid]))[0]
                if fm * flo <= 0.0:
                    hi = mid
                else:
                    lo, flo = mid, fm
            return float(0.5 * (lo + hi))
    return float("nan")


def _err(value: float) -> float:
    """Return ``inf`` for a ``nan`` error, so that the check fails."""
    return float("inf") if math.isnan(value) else float(value)


def _check_flat(model) -> List[AnalyticCheck]:
    return [
        AnalyticCheck(
            f"depth_{v:g}", _err(abs(horizon_depth(model, "strati", v, 500.0, 500.0) - v)), 1.0
        )
        for v in (100.0, 200.0, 300.0, 400.0)
    ]


def _check_dip(model) -> List[AnalyticCheck]:
    s = np.array([(i + 0.5) / 20 for i in range(20)])
    xyz = np.array(
        list(itertools.product(s * BOX_MAXIMUM[0], s * BOX_MAXIMUM[1], s * BOX_MAXIMUM[2]))
    )
    g = np.asarray(model["strati"].evaluate_gradient(xyz), dtype=float)
    g = g[~np.isnan(g).any(axis=1)]
    n = (g / np.linalg.norm(g, axis=1)[:, None]).mean(axis=0)
    n /= np.linalg.norm(n)
    dip = math.degrees(math.acos(n[2]))
    direction = math.degrees(math.atan2(n[0], n[1])) % 360.0
    e_dir = abs((direction - 120.0 + 180.0) % 360.0 - 180.0)
    return [
        AnalyticCheck("dip", _err(abs(dip - 30.0)), 0.5),
        AnalyticCheck("dip_direction", _err(e_dir), 0.5),
    ]


# Known model accuracy limit (interpolation error), see measurements.md.
_THROW_TOL = 2.5


def _check_throw(model) -> List[AnalyticCheck]:
    out = []
    for v in (150.0, 250.0, 350.0):
        left = horizon_depth(model, "strati", v, 200.0, 500.0)
        right = horizon_depth(model, "strati", v, 800.0, 500.0)
        out.append(AnalyticCheck(f"throw_{v:g}", _err(abs(left - right - _THROW)), _THROW_TOL))
    for v in (150.0, 250.0, 350.0):
        left = horizon_depth(model, "strati", v, 200.0, 500.0)
        out.append(AnalyticCheck(f"depth_{v:g}", _err(abs(left - v)), _THROW_TOL))
    return out


def _check_tip(model) -> List[AnalyticCheck]:
    out = []
    for v in (150.0, 250.0, 350.0):
        for y in (50.0, 950.0):
            left = horizon_depth(model, "strati", v, 200.0, y)
            right = horizon_depth(model, "strati", v, 800.0, y)
            out.append(AnalyticCheck(f"tip_offset_{v:g}_{y:g}", _err(abs(left - right)), 1.0))
            out.append(AnalyticCheck(f"tip_depth_{v:g}_{y:g}", _err(abs(right - v)), 1.0))
    return out


def _check_unconformity(model) -> List[AnalyticCheck]:
    c = [
        (np.arange(n) + 0.5) / n * (hi - lo) + lo
        for n, lo, hi in zip(_GRID, BOX_ORIGIN, BOX_MAXIMUM)
    ]
    xyz = np.array(list(itertools.product(*c)))
    ids = np.asarray(model.evaluate_model(xyz))
    ids_up, ids_low = {2, 3}, {0, 1}
    wrong_up = (xyz[:, 2] > _UPPER_LEVEL + 1.0) & ~np.isin(ids, list(ids_up))
    wrong_low = (xyz[:, 2] < _UPPER_LEVEL - 1.0) & ~np.isin(ids, list(ids_low))
    return [AnalyticCheck("cut", float(np.count_nonzero(wrong_up | wrong_low)) / len(xyz), 0.0)]


def _check_onlap(model) -> List[AnalyticCheck]:
    c = [
        (np.arange(n) + 0.5) / n * (hi - lo) + lo
        for n, lo, hi in zip(_GRID, BOX_ORIGIN, BOX_MAXIMUM)
    ]
    xyz = np.array(list(itertools.product(*c)))
    ids = np.asarray(model.evaluate_model(xyz))
    wrong_up = (xyz[:, 2] > _ONLAP_LEVEL + 1.0) & ~np.isin(ids, [2, 3])
    wrong_low = (xyz[:, 2] < _ONLAP_LEVEL - 1.0) & ~np.isin(ids, [0, 1])
    out = [AnalyticCheck("extent", float(np.count_nonzero(wrong_up | wrong_low)) / len(xyz), 0.0)]
    # The unit ids at five heights: the upper group lies on the onlap surface.
    heights = ((50.0, 0), (150.0, 1), (250.0, 2), (350.0, 3), (450.0, 3))
    pts = np.array([(500.0, 500.0, z) for z, _ in heights])
    found = np.asarray(model.evaluate_model(pts))
    for (z, expected), got in zip(heights, found):
        out.append(AnalyticCheck(f"unit_id_{z:g}", float(abs(got - expected)), 0.0))
    return out


# Known model accuracy limit (outer horizons about 22.8 m), see measurements.md.
_FOLD_TOL = 25.0


def _check_fold(model) -> List[AnalyticCheck]:
    lines = np.linspace(100.0, 900.0, 20)
    out = []
    for z0 in _FOLD_Z0:
        worst = 0.0
        for x, y in itertools.product(lines, lines):
            truth = z0 + _AMP * math.sin(_K * x)
            worst = max(worst, _err(abs(horizon_depth(model, "s0", z0 - 250.0, x, y) - truth)))
        out.append(AnalyticCheck(f"depth_{z0:g}", worst, _FOLD_TOL))
    return out


def _check_splay(model) -> List[AnalyticCheck]:
    out = []
    for y in (700.0, 800.0):
        x = np.linspace(500.0, 1000.0, 201)

        def g(xx):
            pts = np.column_stack([xx, np.full(len(xx), y), np.full(len(xx), 250.0)])
            return np.asarray(model["fault_b"].evaluate_value(pts), dtype=float)

        f, found = g(x), float("nan")
        for i in range(len(x) - 1):
            if f[i] * f[i + 1] <= 0.0:
                lo, hi, flo = x[i], x[i + 1], f[i]
                while hi - lo > 1e-6:
                    mid = 0.5 * (lo + hi)
                    fm = g(np.array([mid]))[0]
                    if fm * flo <= 0.0:
                        hi = mid
                    else:
                        lo, flo = mid, fm
                found = 0.5 * (lo + hi)
                break
        truth = _P0[0] + (y - _P0[1]) * 0.5 / (math.sqrt(3.0) / 2.0)
        out.append(AnalyticCheck(f"splay_trace_{y:g}", _err(abs(found - truth)), 1.0))
    return out


def _check_abut(model) -> List[AnalyticCheck]:
    out = []
    for name, v, x, y, truth in (
        ("abut_displaced", 250.0, 550.0, 800.0, 310.0),
        ("abut_footwall", 250.0, 550.0, 400.0, 250.0),
        ("abut_outside", 250.0, 300.0, 800.0, 250.0),
    ):
        depth = horizon_depth(model, "strati", v, x, y)
        out.append(AnalyticCheck(name, _err(abs(depth - truth)), _THROW_TOL))
    return out


_SIDE_X = (100.0, 300.0, 700.0, 900.0)
_PROBE_Z = (300.0, 350.0, 400.0)


def _values(model, feature: str, xs, zs) -> np.ndarray:
    """Return the values of a feature at the points ``xs`` x ``_XY`` x ``zs``."""
    xyz = np.array([(x, y, z) for x, y, z in itertools.product(xs, _XY, zs)])
    return np.asarray(model[feature].evaluate_value(xyz), dtype=float)


def _wrong_state(model, feature: str, xs, zs, active: bool) -> float:
    """Return the number of points where the feature is not in the stated state."""
    found = ~np.isnan(_values(model, feature, xs, zs))
    return float(np.count_nonzero(found != active))


def _check_domain(model) -> List[AnalyticCheck]:
    # The older group is cropped to x >= 500, the younger group to x <= 500.
    out = []
    for name, here, there in (
        ("older", (700.0, 900.0), (100.0, 300.0)),
        ("younger", (100.0, 300.0), (700.0, 900.0)),
    ):
        wrong = _wrong_state(model, name, here, _PROBE_Z, True)
        wrong += _wrong_state(model, name, there, _PROBE_Z, False)
        out.append(AnalyticCheck(f"domain_{name}", wrong, 0.0))
        found = _values(model, name, here, _PROBE_Z)
        truth = np.array([z for _ in here for _ in _XY for z in _PROBE_Z])
        out.append(AnalyticCheck(f"value_{name}", _err(float(np.max(np.abs(found - truth)))), 1.0))
    return out


def _check_regions(model) -> List[AnalyticCheck]:
    # The source is zero at z = 250: upper and top live above it, the fault below it.
    low, high = (100.0, 150.0, 200.0), _PROBE_Z
    out = []
    for name in ("upper", "top"):
        # The low points come first: a region with no point takes its point from them.
        wrong = _wrong_state(model, name, _SIDE_X, low, False)
        wrong += _wrong_state(model, name, _SIDE_X, high, True)
        out.append(AnalyticCheck(f"region_{name}", wrong, 0.0))
    wrong = _wrong_state(model, "fault", _SIDE_X, low, True)
    wrong += _wrong_state(model, "fault", _SIDE_X, high, False)
    out.append(AnalyticCheck("region_fault", wrong, 0.0))
    found = _values(model, "upper", _SIDE_X, high)
    truth = np.array([z for _ in _SIDE_X for _ in _XY for z in high])
    out.append(AnalyticCheck("value_upper", _err(float(np.max(np.abs(found - truth)))), 1.0))
    return out


_CHECKS: Dict[str, Callable[[object], List[AnalyticCheck]]] = {
    "flat_layers": _check_flat,
    "dipping_plane": _check_dip,
    "fault_throw": _check_throw,
    "fault_tip": _check_tip,
    "erosional_unconformity": _check_unconformity,
    "onlap_unconformity": _check_onlap,
    "fold": _check_fold,
    "fault_splay": _check_splay,
    "abutting_fault": _check_abut,
    "domain_fault": _check_domain,
    "regions": _check_regions,
}


def check(name: str, model) -> List[AnalyticCheck]:
    """Check a built model against the generating geometry.

    Returns
    -------
    list of AnalyticCheck
        Never empty. Each item has an error and its tolerance.
    """
    return _CHECKS[name](model)
