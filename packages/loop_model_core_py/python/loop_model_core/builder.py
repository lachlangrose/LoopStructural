"""The recipe builder of the engine model.

A `RecipeBuilder` collects a box, a table and features with ``add_*`` methods.
It writes a version 3 recipe mapping and gives it to ``Model.from_dict``. The
engine loader stays the only full check of the recipe.
"""

from __future__ import annotations

import copy
import difflib
import html
import math
import os
import warnings
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from typing import Any, Union

import numpy as np
from numpy.typing import ArrayLike

from ._builder_table import GroupRanges, _Columns, dropped_rows, inline, merge, read_table
from .loop_model_core import Model

_SCHEMA = "LoopStructural.GeologicalModelRecipe"
_VERSION = 3

# The keys of the settings structs of `recipe.rs` (serde names).
_FOLIATION_SETTINGS = frozenset(
    {
        "buffer",
        "cgw",
        "cpw",
        "gpw",
        "interpolatortype",
        "ipw",
        "nelements",
        "npw",
        "position_tolerance",
        "regularisation",
        "solver",
        "solver_kwargs",
        "tol",
        "tpw",
    }
)
# The engine intrusion reads the scalar settings of a foliation. It accepts only
# the interpolator FDI, and the loader checks that value.
_INTRUSION_SETTINGS = _FOLIATION_SETTINGS
_FAULT_SETTINGS = frozenset(
    {
        "buffer",
        "cpw",
        "fault_bounding_box_buffer",
        "fault_buffer",
        "fault_center",
        "fault_dip",
        "fault_dip_anisotropy",
        "fault_normal_vector",
        "fault_pitch",
        "fault_slip_vector",
        "fault_trace_anisotropy",
        "force_mesh_geometry",
        "gpw",
        "intermediate_axis",
        "interpolatortype",
        "ipw",
        "major_axis",
        "minor_axis",
        "nelements",
        "npw",
        "orthogonal_sample_rule",
        "points",
        "position_tolerance",
        "regularisation",
        "solver",
        "solver_kwargs",
        "step",
        "tol",
        "tpw",
        "w1",
        "w2",
        "w3",
    }
)
_FRAME_SETTINGS = frozenset(
    {
        "buffer",
        "cpw",
        "gpw",
        "interpolatortype",
        "ipw",
        "nelements",
        "npw",
        "orthogonal_sample_rule",
        "position_tolerance",
        "regularisation",
        "solver",
        "solver_kwargs",
        "step",
        "tol",
        "tpw",
        "w1",
        "w2",
        "w3",
    }
)
_FOLDED_FOLIATION_SETTINGS = frozenset(
    {
        "av_fold_axis",
        "axis_calculate_wavelength",
        "axis_profile",
        "axis_profile_type",
        "axis_wl",
        "buffer",
        "cgw",
        "cpw",
        "fold_axis",
        "fold_axis_w",
        "fold_norm",
        "fold_normalisation",
        "fold_orientation",
        "fold_regularisation",
        "fold_weights",
        "gpw",
        "interpolatortype",
        "invert_fold_norm",
        "ipw",
        "limb_calculate_wavelength",
        "limb_profile",
        "limb_profile_type",
        "limb_wl",
        "nelements",
        "npw",
        "position_tolerance",
        "regularisation",
        "solver",
        "solver_kwargs",
        "svario",
        "tol",
        "tpw",
    }
)
_FOLDED_FRAME_SETTINGS = frozenset(
    {
        "av_fold_axis",
        "axis_calculate_wavelength",
        "axis_profile",
        "axis_profile_type",
        "axis_wl",
        "buffer",
        "cpw",
        "fold_axis",
        "fold_axis_w",
        "fold_norm",
        "fold_normalisation",
        "fold_orientation",
        "fold_regularisation",
        "fold_weights",
        "gpw",
        "interpolatortype",
        "ipw",
        "limb_calculate_wavelength",
        "limb_profile",
        "limb_profile_type",
        "limb_wl",
        "nelements",
        "npw",
        "orthogonal_sample_rule",
        "position_tolerance",
        "regularisation",
        "solver",
        "solver_kwargs",
        "step",
        "svario",
        "tol",
        "tpw",
        "w1",
        "w2",
        "w3",
    }
)

_INTERPOLATORS = ("FDI", "PLI", "P1", "P2", "P2Fold", "DFI", "FDI_CN", "P1_CN")
_BASEMENT_KEYS = ("name", "id", "colour")
_PROFILE_NAMES = ("BaseFault", "BaseFault3D")

# Settings keys that need a check of the value type. Other keys pass as they are.
_VECTOR_KEYS = frozenset(
    {
        "fault_center",
        "fault_normal_vector",
        "fault_slip_vector",
        "fold_axis",
        "fold_regularisation",
    }
)
_BOOL_KEYS = frozenset(
    {
        "av_fold_axis",
        "axis_calculate_wavelength",
        "force_mesh_geometry",
        "invert_fold_norm",
        "limb_calculate_wavelength",
        "points",
        "svario",
    }
)
_INT_KEYS = frozenset({"step"})
_NUMBER_KEYS = frozenset(
    {
        "axis_wl",
        "buffer",
        "cgw",
        "cpw",
        "fault_bounding_box_buffer",
        "fault_buffer",
        "fault_dip",
        "fault_dip_anisotropy",
        "fault_pitch",
        "fault_trace_anisotropy",
        "fold_axis_w",
        "fold_norm",
        "fold_normalisation",
        "fold_orientation",
        "gpw",
        "intermediate_axis",
        "ipw",
        "limb_wl",
        "major_axis",
        "minor_axis",
        "nelements",
        "npw",
        "position_tolerance",
        "tol",
        "tpw",
        "w1",
        "w2",
        "w3",
    }
)

# v1 arguments that the engine does not support: argument -> (methods, reason).
# `None` as the methods means all methods.
_UNSUPPORTED: dict[str, tuple[tuple[str, ...] | None, str]] = {
    "index": (None, "the history order is the call order"),
    "damp": (None, "the engine solver has no damping option"),
    "splayregion": (
        ("add_fault",),
        "a Python function is not accepted; the engine makes the splay region",
    ),
    "data_region": (("add_fault",), "v1 ignores it too"),
    "fault_extent": (("add_fault",), "use major_axis, minor_axis, intermediate_axis"),
    "fault_influence": (("add_fault",), "use major_axis, minor_axis, intermediate_axis"),
    "fault_vectical_radius": (("add_fault",), "use major_axis, minor_axis, intermediate_axis"),
    **dict.fromkeys(
        (
            "intrusion_frame_name",
            "intrusion_frame_parameters",
            "intrusion_lateral_extent_model",
            "intrusion_vertical_extent_model",
            "geometric_scaling_parameters",
        ),
        (("add_intrusion",), "the engine intrusion has no frame or extent models (spec 032)"),
    ),
}

Table = Union[Mapping[str, Sequence[object]], object]


class FeatureHandle:
    """The handle of a feature or an event of a `RecipeBuilder`.

    Parameters
    ----------
    name : str
        The name of the feature or event.
    kind : str
        One of ``"foliation"``, ``"fault"``, ``"fold_frame"``,
        ``"folded_foliation"``, ``"folded_fold_frame"``, ``"domain_fault"``,
        ``"unconformity"`` or ``"intrusion"``.
    """

    __slots__ = ("kind", "name")

    def __init__(self, name: str, kind: str) -> None:
        self.name = name
        self.kind = kind

    def __str__(self) -> str:
        """Return the name."""
        return self.name

    def __repr__(self) -> str:
        """Return the name and the kind."""
        return f"FeatureHandle({self.name!r}, kind={self.kind!r})"

    def __eq__(self, other: object) -> bool:
        """Compare by name and kind."""
        if not isinstance(other, FeatureHandle):
            return NotImplemented
        return self.name == other.name and self.kind == other.kind

    def __hash__(self) -> int:
        """Hash the name and the kind."""
        return hash((self.name, self.kind))


Ref = Union[str, FeatureHandle]


def _name_of(value: object, method: str, argument: str) -> str:
    """Return the name of a str or a `FeatureHandle`.

    Parameters
    ----------
    value : str or FeatureHandle
        The reference.
    method : str
        Method name, for the error text.
    argument : str
        Argument name, for the error text.

    Returns
    -------
    str
        The feature name.

    Raises
    ------
    TypeError
        When `value` is neither a str nor a `FeatureHandle`.
    """
    if isinstance(value, FeatureHandle):
        return value.name
    if isinstance(value, str):
        return value
    raise TypeError(f"{method}: the argument '{argument}' must be a str or a FeatureHandle")


def _names_of(values: object, method: str, argument: str) -> list[str]:
    """Return the names of a sequence of references."""
    if isinstance(values, (str, bytes)) or not isinstance(values, Sequence):
        raise TypeError(
            f"{method}: the argument '{argument}' must be a sequence of names or handles"
        )
    return [_name_of(v, method, argument) for v in values]


def _is_real(value: object) -> bool:
    """Return True for an int or a float that is not a bool."""
    return isinstance(value, (int, float, np.integer, np.floating)) and not isinstance(
        value, (bool, np.bool_)
    )


def _number(value: object, method: str, argument: str) -> int | float:
    """Return `value` as a Python number or raise `TypeError`."""
    if not _is_real(value):
        raise TypeError(f"{method}: the argument '{argument}' must be a number")
    return value.item() if isinstance(value, np.generic) else value  # type: ignore[union-attr]


def _vector3(value: object, method: str, argument: str) -> list[float]:
    """Return `value` as a list of 3 floats or raise `TypeError`."""
    message = f"{method}: the argument '{argument}' must be 3 numbers"
    if isinstance(value, (str, bytes)):
        raise TypeError(message)
    try:
        items = list(value)  # type: ignore[call-overload]
    except TypeError:
        raise TypeError(message) from None
    if len(items) != 3 or not all(_is_real(v) for v in items):
        raise TypeError(message)
    return [float(v) for v in items]


def _plain(value: object) -> object:
    """Copy a value to plain Python lists, dicts and numbers."""
    if isinstance(value, np.ndarray):
        return value.tolist()
    if isinstance(value, np.generic):
        return value.item()
    if isinstance(value, Mapping):
        return {k: _plain(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [_plain(v) for v in value]
    return copy.deepcopy(value)


def _convert_setting(method: str, key: str, value: object) -> object:
    """Check the type of one settings value and return a copy of it."""
    if key == "interpolatortype":
        if not isinstance(value, str):
            raise TypeError(f"{method}: the argument 'interpolatortype' must be a str")
        if value not in _INTERPOLATORS:
            raise ValueError(
                f"{method}: the argument 'interpolatortype' must be one of "
                + ", ".join(_INTERPOLATORS)
            )
        return value
    if key in _VECTOR_KEYS:
        return _vector3(value, method, key)
    if key in _BOOL_KEYS:
        if not isinstance(value, (bool, np.bool_)):
            raise TypeError(f"{method}: the argument '{key}' must be a bool")
        return bool(value)
    if key in _INT_KEYS:
        if not isinstance(value, (int, np.integer)) or isinstance(value, (bool, np.bool_)):
            raise TypeError(f"{method}: the argument '{key}' must be an int")
        return int(value)
    if key in _NUMBER_KEYS:
        return _number(value, method, key)
    return _plain(value)


def _collect_settings(
    method: str,
    allowed: frozenset,
    named: Mapping[str, object],
    extra: Mapping[str, object],
    candidates: Sequence[str] = (),
) -> dict[str, Any]:
    """Check the settings arguments of one method and return the settings.

    Parameters
    ----------
    method : str
        Method name, for the error text.
    allowed : frozenset of str
        The settings keys of the kind of feature.
    named : mapping
        The named arguments that go to the settings. A value of None is
        an argument that the user did not give.
    extra : mapping
        The ``**settings`` arguments of the user.
    candidates : sequence of str
        Other argument names of the method, for the "did you mean" text.

    Returns
    -------
    dict
        The settings that the user gave, checked and copied.

    Raises
    ------
    ValueError
        When an argument is not supported by the engine.
    TypeError
        When a key is unknown or a value has the wrong type.
    """
    for key in extra:
        if key in _UNSUPPORTED:
            methods, reason = _UNSUPPORTED[key]
            if methods is None or method in methods:
                raise ValueError(
                    f"{method}: the argument '{key}' is not supported by the engine: {reason}"
                )
    for key in extra:
        if key not in allowed:
            close = difflib.get_close_matches(key, sorted(allowed) + list(candidates), n=1)
            hint = f" (did you mean '{close[0]}'?)" if close else ""
            raise TypeError(f"{method}: unknown argument '{key}'{hint}")
    given = {k: v for k, v in named.items() if v is not None}
    given.update(extra)
    return {key: _convert_setting(method, key, value) for key, value in given.items()}


@dataclass
class _Feature:
    """One feature entry of the recipe.

    Attributes
    ----------
    name : str
        Feature name.
    kind : str
        Kind of the recipe entry.
    entry : dict
        The recipe entry, with no ``faults`` key that the builder makes at the end.
    auto_faults : bool
        True when ``faults`` are the faults that are added later (OP2).
    """

    name: str
    kind: str
    entry: dict[str, Any]
    auto_faults: bool = False


@dataclass
class _Group:
    """The state of one group (a foliation with ``units``).

    Attributes
    ----------
    name : str
        The feature name, which is also the group name.
    units : list of dict
        The units from the base up. Keys: ``name`` and, when set, ``thickness``
        (None for no thickness), ``id`` and ``colour``.
    base : float
        The base value of the group.
    base_given : bool
        True when the user gave ``base_value``.
    settings : dict
        The settings that the user gave. They go into the group block.
    feature : str or None
        The name of a feature entry that holds the settings (a folded
        foliation). The group block then has ``feature`` and no settings.
    erode : str or None
        The event name of the erode unconformity, if there is one.
    onlap : str or None
        The event name of the onlap unconformity, if there is one.
    """

    name: str
    units: list[dict[str, Any]]
    base: float
    base_given: bool
    settings: dict[str, Any]
    feature: str | None = None
    erode: str | None = None
    onlap: str | None = None

    def ranges(self) -> GroupRanges:
        """Return the unit ranges of the group."""
        result = GroupRanges()
        lower = self.base
        for unit in self.units:
            thickness = unit.get("thickness")
            upper = math.inf if thickness is None else lower + thickness
            result.units.append(unit["name"])
            result.lower.append(lower)
            result.upper.append(upper)
            lower = upper
        return result

    def events(self) -> list[dict[str, Any]]:
        """Return the history events of the group, with the unconformities."""
        events: list[dict[str, Any]] = []
        if self.erode is not None:
            events.append({"kind": "unconformity", "name": self.erode, "type": "erode"})
        for index, unit in enumerate(self.units):
            event: dict[str, Any] = {"kind": "unit", "name": unit["name"]}
            for key in ("id", "colour"):
                if key in unit:
                    event[key] = unit[key]
            thickness = unit.get("thickness")
            if thickness is not None and math.isfinite(thickness):
                event["thickness"] = thickness
            if index == 0:
                group: dict[str, Any] = {"name": self.name}
                if self.base != 0.0 or self.base_given:
                    group["base_value"] = self.base
                if self.feature is not None:
                    group["feature"] = self.feature
                elif self.settings:
                    group["settings"] = copy.deepcopy(self.settings)
                event["group"] = group
            events.append(event)
        if self.onlap is not None:
            events.append({"kind": "unconformity", "name": self.onlap, "type": "onlap"})
        return events


_DISPLAY_HEADER = ("name", "kind", "method", "rows")
_UNIT_KEYS = ("name", "thickness", "id", "colour")


class RecipeBuilder:
    """A builder of a version 3 recipe of the engine.

    Parameters
    ----------
    origin : array_like
        The lower corner of the box, 3 numbers.
    maximum : array_like
        The upper corner of the box, 3 numbers.
    nsteps : array_like of int, optional
        The number of steps on each axis (each at least 2). Default: the v1
        rule for 10,000 elements.
    local_origin : array_like, optional
        The local origin, 3 numbers.
    local_rotation : array_like, optional
        The local rotation, a 3 by 3 matrix.
    data : mapping or data frame, optional
        The model table. It needs the columns X, Y, Z and feature_name. A
        vector row has the columns vx, vy, vz and vector_type. A table of the
        version 2 is refused; `import_orientations` changes it.
    basement : bool or mapping, optional
        None or True: the engine default basement. False: no basement. A
        mapping: the basement event with the keys ``name``, ``id``, ``colour``.

    Notes
    -----
    The methods `add_normals`, `add_gradients` and `add_tangents` add vector
    rows to a feature that is added already. The static method
    `import_orientations` changes the columns of the version 2 to the vector
    columns.

    Raises
    ------
    TypeError
        When an argument has the wrong type.
    ValueError
        When a value is not valid.
    """

    def __init__(
        self,
        origin: ArrayLike,
        maximum: ArrayLike,
        *,
        nsteps: ArrayLike = None,
        local_origin: ArrayLike = None,
        local_rotation: ArrayLike = None,
        data: Table | None = None,
        basement: bool | Mapping[str, object] | None = None,
    ) -> None:
        method = "RecipeBuilder"
        low = _vector3(origin, method, "origin")
        high = _vector3(maximum, method, "maximum")
        if any(h <= lo for lo, h in zip(low, high)):
            raise ValueError(f"{method}: each item of 'maximum' must be above 'origin'")
        box: dict[str, Any] = {"origin": low, "maximum": high}
        box["nsteps"] = self._nsteps(nsteps, low, high)
        if local_origin is not None:
            box["local_origin"] = _vector3(local_origin, method, "local_origin")
        if local_rotation is not None:
            box["local_rotation"] = self._rotation(local_rotation)
        self._box = box
        self._model_table: _Columns | None = None
        if data is not None:
            self._model_table = read_table(data, method, "data", ["X", "Y", "Z", "feature_name"])
        self._history: list[dict[str, Any]] = []
        if basement is not None and basement is not True:
            self._history.append(self._basement_event(basement))
        # One ordered list of features and one of history events. Each call
        # of an ``add_*`` method adds to them in the call order (FR-004).
        self._features: list[_Feature] = []
        self._own: dict[str, _Columns] = {}
        # Vector rows of the setters, one table for each call (D7).
        self._vectors: list[_Columns] = []
        self._names: dict[str, str] = {}
        self._groups: dict[str, _Group] = {}
        self._unit_names: dict[str, str] = {}
        # The event name (the intrusion unit) of each intrusion feature.
        self._intrusions: dict[str, str] = {}
        self._added = 0

    # --- the box and the basement -------------------------------------------

    @staticmethod
    def _nsteps(nsteps: ArrayLike | None, low: list[float], high: list[float]) -> list[int]:
        """Check `nsteps`, or compute the v1 default."""
        method = "RecipeBuilder"
        if nsteps is None:
            extent = [h - lo for lo, h in zip(low, high)]
            step = (extent[0] * extent[1] * extent[2] / 10000) ** (1 / 3)
            return [math.ceil(e / step) for e in extent]
        message = f"{method}: the argument 'nsteps' must be 3 integers"
        try:
            items = list(nsteps)
        except TypeError:
            raise TypeError(message) from None
        if len(items) != 3 or not all(_is_real(v) and float(v) == int(v) for v in items):
            raise TypeError(message)
        result = [int(v) for v in items]
        if any(v < 2 for v in result):
            raise ValueError(f"{method}: each item of 'nsteps' must be at least 2")
        return result

    @staticmethod
    def _rotation(value: ArrayLike) -> list[list[float]]:
        """Check a 3 by 3 matrix."""
        message = "RecipeBuilder: the argument 'local_rotation' must be a 3 by 3 matrix"
        try:
            matrix = np.asarray(value, dtype=float)
        except (TypeError, ValueError):
            raise TypeError(message) from None
        if matrix.shape != (3, 3):
            raise TypeError(message)
        return matrix.tolist()

    @staticmethod
    def _basement_event(basement: bool | Mapping[str, object] | None) -> dict[str, Any]:
        """Make the basement event of the argument `basement`."""
        if basement is False:
            return {"kind": "basement", "enabled": False}
        if not isinstance(basement, Mapping):
            raise TypeError(
                "RecipeBuilder: the argument 'basement' must be None, a bool or a mapping"
            )
        bad = [k for k in basement if k not in _BASEMENT_KEYS]
        if bad:
            raise TypeError(
                f"RecipeBuilder: the argument 'basement' has unknown key '{bad[0]}'; "
                "use name, id or colour"
            )
        event: dict[str, Any] = {"kind": "basement"}
        event.update({k: _plain(v) for k, v in basement.items()})
        return event

    # --- shared steps of the add methods ------------------------------------

    def _claim(self, method: str, name: object, kind: str) -> str:
        """Check a new name and keep it. Return the name."""
        if not isinstance(name, str):
            raise TypeError(f"{method}: the argument 'name' must be a str")
        if not name:
            raise ValueError(f"{method}: the argument 'name' must not be empty")
        if name in self._names:
            raise ValueError(
                f"{method}: the name '{name}' is already used by the {self._names[name]} '{name}'"
            )
        self._names[name] = kind
        self._added += 1
        return name

    def _check_name(self, method: str, name: object) -> None:
        """Check a new name with no change of the state."""
        if not isinstance(name, str):
            raise TypeError(f"{method}: the argument 'name' must be a str")
        if not name:
            raise ValueError(f"{method}: the argument 'name' must not be empty")
        if name in self._names:
            raise ValueError(
                f"{method}: the name '{name}' is already used by the {self._names[name]} '{name}'"
            )
        if name in self._intrusions.values():
            # The name of an intrusion event is a unit name, not a feature name.
            raise ValueError(f"{method}: the name '{name}' is already used by the intrusion event")

    def _read_own(self, method: str, name: str, data: Table) -> _Columns | None:
        """Read the rows that are given with a feature. Warn when they replace rows."""
        if data is None:
            return None
        cols = read_table(data, method, "data", ["X", "Y", "Z"])
        count = len(cols)
        cols.data["feature_name"] = np.full(count, name, dtype=object)
        if "feature_name" not in cols.names:
            cols.names.append("feature_name")
        replaced = dropped_rows(self._model_table, name)
        if replaced > 0 and count > 0:
            warnings.warn(
                f"{method}: the rows given with '{name}' replace {replaced} rows of the model table",
                UserWarning,
                stacklevel=3,
            )
        return cols

    def _claim_units(self, method: str, group: str, units: list[dict[str, Any]]) -> None:
        """Check that the unit names are new, then keep them."""
        seen: dict[str, str] = {}
        for unit in units:
            name = unit["name"]
            owner = self._unit_names.get(name) or seen.get(name)
            if owner is not None:
                if owner in self._intrusions:
                    raise ValueError(
                        f"{method}: the unit name '{name}' is already used by the intrusion "
                        f"event '{self._intrusions[owner]}'"
                    )
                raise ValueError(
                    f"{method}: the unit name '{name}' is already used by a unit of the group "
                    f"'{owner}'"
                )
            seen[name] = group
        self._unit_names.update(seen)

    def _group_ranges(self) -> dict[str, GroupRanges]:
        """Return the unit ranges of the groups, by feature name.

        The ranges follow the unconformities that were added to the group.
        """
        return {name: group.ranges() for name, group in self._groups.items()}

    def _history_events(self) -> list[dict[str, Any]]:
        """Return the history events in order, with a copy of each.

        A group is one entry of the history list. Its unit events and its
        unconformity events are made here, so a later unconformity changes
        them.
        """
        events: list[dict[str, Any]] = []
        for item in self._history:
            if item["kind"] == "_group":
                events.extend(self._groups[item["name"]].events())
            else:
                events.append(copy.deepcopy(item))
        return events

    @staticmethod
    def import_orientations(table: Table, *, vector_type: str = "gradient") -> dict[str, list]:
        """Import the strike, dip and old vector columns of a table.

        Parameters
        ----------
        table : mapping or data frame
            A table with the columns of the version 2.
        vector_type : str
            The vector type of the rows: ``"normal"``, ``"gradient"`` or
            ``"tangent"``.

        Returns
        -------
        dict
            The result of `Model.import_orientations`: the table with the
            columns ``vx``, ``vy``, ``vz`` and ``vector_type``.
        """
        return Model.import_orientations(table, vector_type=vector_type)

    def add_normals(
        self,
        feature: Ref,
        positions: ArrayLike,
        vectors: ArrayLike,
        *,
        weights: ArrayLike | None = None,
    ) -> None:
        """Add normal vectors to a feature.

        Parameters
        ----------
        feature : str or FeatureHandle
            A feature that is added already.
        positions : array_like
            The positions, shape (n, 3).
        vectors : array_like
            The normal vectors, shape (n, 3).
        weights : array_like, optional
            The weight of each row, shape (n,).

        Raises
        ------
        ValueError
            When the feature is not added, or a shape is not valid.
        """
        self._add_vectors("add_normals", feature, positions, vectors, weights, "normal")

    def add_gradients(
        self,
        feature: Ref,
        positions: ArrayLike,
        vectors: ArrayLike,
        *,
        weights: ArrayLike | None = None,
    ) -> None:
        """Add gradient vectors to a feature.

        Parameters
        ----------
        feature : str or FeatureHandle
            A feature that is added already.
        positions : array_like
            The positions, shape (n, 3).
        vectors : array_like
            The gradient vectors, shape (n, 3).
        weights : array_like, optional
            The weight of each row, shape (n,).

        Raises
        ------
        ValueError
            When the feature is not added, or a shape is not valid.
        """
        self._add_vectors("add_gradients", feature, positions, vectors, weights, "gradient")

    def add_tangents(
        self,
        feature: Ref,
        positions: ArrayLike,
        vectors: ArrayLike,
        *,
        weights: ArrayLike | None = None,
    ) -> None:
        """Add tangent vectors to a feature.

        Parameters
        ----------
        feature : str or FeatureHandle
            A feature that is added already.
        positions : array_like
            The positions, shape (n, 3).
        vectors : array_like
            The tangent vectors, shape (n, 3).
        weights : array_like, optional
            The weight of each row, shape (n,).

        Raises
        ------
        ValueError
            When the feature is not added, or a shape is not valid.
        """
        self._add_vectors("add_tangents", feature, positions, vectors, weights, "tangent")

    def _add_vectors(
        self,
        method: str,
        feature: Ref,
        positions: ArrayLike,
        vectors: ArrayLike,
        weights: ArrayLike | None,
        vector_type: str,
    ) -> None:
        """Check the arguments of a setter and copy its rows (D7)."""
        name = _name_of(feature, method, "feature")
        if not any(f.name == name for f in self._features):
            raise ValueError(f"{method}: the feature '{name}' is not added")
        arrays = {}
        for argument, value in (("positions", positions), ("vectors", vectors)):
            array = np.array(value, dtype=float)
            if array.ndim != 2 or array.shape[1] != 3:
                raise ValueError(
                    f"{method}: the argument '{argument}' must have the shape (n, 3), "
                    f"not {array.shape}"
                )
            arrays[argument] = array
        count = len(arrays["positions"])
        if len(arrays["vectors"]) != count:
            raise ValueError(
                f"{method}: 'positions' has {count} rows, but 'vectors' has "
                f"{len(arrays['vectors'])}"
            )
        data: dict[str, np.ndarray] = {}
        for k, column in enumerate(("X", "Y", "Z")):
            data[column] = arrays["positions"][:, k].copy()
        data["feature_name"] = np.full(count, name, dtype=object)
        for k, column in enumerate(("vx", "vy", "vz")):
            data[column] = arrays["vectors"][:, k].copy()
        data["vector_type"] = np.full(count, vector_type, dtype=object)
        if weights is not None:
            weight = np.array(weights, dtype=float)
            if weight.shape != (count,):
                raise ValueError(
                    f"{method}: the argument 'weights' must have the shape ({count},), "
                    f"not {weight.shape}"
                )
            data["w"] = weight
        self._vectors.append(_Columns(list(data), data))

    @staticmethod
    def _parse_units(method: str, units: object) -> list[dict[str, Any]]:
        """Check the argument `units` and return a copy as a list of dicts."""
        if isinstance(units, (str, bytes)) or not isinstance(units, Sequence):
            raise TypeError(f"{method}: the argument 'units' must be a sequence of str or mapping")
        if len(units) == 0:
            raise ValueError(f"{method}: the argument 'units' must not be empty")
        result: list[dict[str, Any]] = []
        for item in units:
            if isinstance(item, str):
                item = {"name": item}
            if not isinstance(item, Mapping):
                raise TypeError(f"{method}: each item of 'units' must be a str or a mapping")
            for key in item:
                if key not in _UNIT_KEYS:
                    raise TypeError(
                        f"{method}: the item of 'units' has unknown key '{key}'; "
                        "use name, thickness, id or colour"
                    )
            name = item.get("name")
            if not isinstance(name, str) or not name:
                raise TypeError(f"{method}: each item of 'units' needs a 'name' that is a str")
            unit: dict[str, Any] = {"name": name}
            if item.get("thickness") is not None:
                thickness = float(_number(item["thickness"], method, "units"))
                if math.isnan(thickness) or thickness <= 0.0:
                    raise ValueError(
                        f"{method}: the 'thickness' of the unit '{name}' must be above 0"
                    )
                unit["thickness"] = thickness
            if "id" in item:
                if not isinstance(item["id"], (int, np.integer)) or isinstance(item["id"], bool):
                    raise TypeError(
                        f"{method}: the 'id' of the unit '{name}' in 'units' must be an int"
                    )
                unit["id"] = int(item["id"])
            if "colour" in item:
                if not isinstance(item["colour"], str):
                    raise TypeError(
                        f"{method}: the 'colour' of the unit '{name}' in 'units' must be a str"
                    )
                unit["colour"] = item["colour"]
            result.append(unit)
        return result

    # --- story 1: foliations and faults -------------------------------------

    def add_foliation(
        self,
        name: str,
        *,
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        tol: float | None = None,
        faults: Sequence[Ref] | None = None,
        units: Sequence[Any] | None = None,
        base_value: float | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a foliation.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        data : mapping or data frame, optional
            The rows of the feature. They need X, Y and Z. They replace the
            rows of the model table that have the same feature name.
        interpolatortype : str, optional
            One of FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN.
        nelements : float, optional
            The number of elements.
        tol : float, optional
            The solver tolerance.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut the foliation. Default: the faults that are
            added after the foliation, youngest first.
        units : sequence of str or mapping, optional
            The units of a group, from the base up. An item is a name or a
            mapping with ``name`` and, optionally, ``thickness``, ``id`` and
            ``colour``. A foliation with units adds no feature entry.
        base_value : float, optional
            The base value of a group. It needs ``units``. Default: 0.0.
        **settings
            Other settings keys of a foliation, for example ``regularisation``.

        Returns
        -------
        FeatureHandle
            The handle of the foliation.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When the name is used, or an argument is not supported.
        """
        method = "add_foliation"
        collected = _collect_settings(
            method,
            _FOLIATION_SETTINGS,
            {"interpolatortype": interpolatortype, "nelements": nelements, "tol": tol},
            settings,
            ("data", "faults", "units", "base_value"),
        )
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        group_units = None
        if units is not None:
            if faults is not None:
                raise ValueError(
                    f"{method}: the argument 'faults' is not supported by the engine: "
                    "the history gives the faults of a group"
                )
            group_units = self._parse_units(method, units)
        elif base_value is not None:
            raise ValueError(f"{method}: the argument 'base_value' needs 'units'")
        base = 0.0 if base_value is None else float(_number(base_value, method, "base_value"))
        self._check_name(method, name)
        own = self._read_own(method, name, data)
        if group_units is not None:
            self._claim_units(method, name, group_units)
        self._claim(method, name, "foliation")
        if own is not None:
            self._own[name] = own
        if group_units is not None:
            self._groups[name] = _Group(name, group_units, base, base_value is not None, collected)
            self._history.append({"kind": "_group", "name": name})
            return FeatureHandle(name, "foliation")
        entry: dict[str, Any] = {"kind": "foliation", "name": name}
        if collected:
            entry["settings"] = collected
        if user_faults:
            entry["faults"] = user_faults
        self._features.append(_Feature(name, "foliation", entry, auto_faults=faults is None))
        return FeatureHandle(name, "foliation")

    def add_fault(
        self,
        name: str,
        displacement: float,
        *,
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        tol: float | None = None,
        fault_slip_vector: ArrayLike = None,
        fault_normal_vector: ArrayLike = None,
        fault_center: ArrayLike = None,
        major_axis: float | None = None,
        minor_axis: float | None = None,
        intermediate_axis: float | None = None,
        faultfunction: str | Mapping[str, object] | None = None,
        faults: Sequence[Ref] | None = None,
        force_mesh_geometry: bool | None = None,
        points: bool | None = None,
        fault_buffer: float | None = None,
        fault_trace_anisotropy: float | None = None,
        fault_dip: float | None = None,
        fault_dip_anisotropy: float | None = None,
        fault_pitch: float | None = None,
        splay: Ref | None = None,
        steps: int | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a fault.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        displacement : float
            The displacement of the fault.
        data : mapping or data frame, optional
            The rows of the fault. They need X, Y and Z.
        interpolatortype, nelements, tol : optional
            The settings of the solve.
        fault_slip_vector, fault_normal_vector, fault_center : array_like, optional
            The fault frame, 3 numbers each.
        major_axis, minor_axis, intermediate_axis : float, optional
            The fault axes.
        faultfunction : str or mapping, optional
            ``"BaseFault"``, ``"BaseFault3D"`` or a version 3 profile mapping.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut this fault.
        force_mesh_geometry, points : bool, optional
            Fault settings.
        fault_buffer, fault_trace_anisotropy, fault_dip, fault_dip_anisotropy : float, optional
            Fault settings.
        fault_pitch : float, optional
            The fault pitch.
        splay : str or FeatureHandle, optional
            The parent fault of a splay fault.
        steps : int, optional
            The number of restore steps.
        **settings
            Other settings keys of a fault, for example ``regularisation``.

        Returns
        -------
        FeatureHandle
            The handle of the fault.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When the name is used, or an argument is not supported.
        """
        method = "add_fault"
        collected = _collect_settings(
            method,
            _FAULT_SETTINGS,
            {
                "interpolatortype": interpolatortype,
                "nelements": nelements,
                "tol": tol,
                "fault_slip_vector": fault_slip_vector,
                "fault_normal_vector": fault_normal_vector,
                "fault_center": fault_center,
                "major_axis": major_axis,
                "minor_axis": minor_axis,
                "intermediate_axis": intermediate_axis,
                "force_mesh_geometry": force_mesh_geometry,
                "points": points,
                "fault_buffer": fault_buffer,
                "fault_trace_anisotropy": fault_trace_anisotropy,
                "fault_dip": fault_dip,
                "fault_dip_anisotropy": fault_dip_anisotropy,
                "fault_pitch": fault_pitch,
            },
            settings,
            ("data", "faults", "faultfunction", "splay", "steps"),
        )
        shift = _number(displacement, method, "displacement")
        profile = self._profile(method, faultfunction)
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        splays = None if splay is None else [_name_of(splay, method, "splay")]
        if steps is not None and (
            not isinstance(steps, (int, np.integer)) or isinstance(steps, bool)
        ):
            raise TypeError(f"{method}: the argument 'steps' must be an int")
        self._check_name(method, name)
        own = self._read_own(method, name, data)
        self._claim(method, name, "fault")
        if own is not None:
            self._own[name] = own
        entry: dict[str, Any] = {"kind": "fault", "name": name, "displacement": float(shift)}
        if collected:
            entry["settings"] = collected
        if profile is not None:
            entry["profile"] = profile
        if user_faults:
            entry["faults"] = user_faults
        if splays:
            entry["splays"] = splays
        if steps is not None:
            entry["steps"] = int(steps)
        self._features.append(_Feature(name, "fault", entry))
        self._history.append({"kind": "fault", "feature": name})
        return FeatureHandle(name, "fault")

    @staticmethod
    def _profile(method: str, faultfunction: object) -> dict[str, Any] | None:
        """Make the ``profile`` key of a fault from the argument `faultfunction`."""
        if faultfunction is None:
            return None
        if isinstance(faultfunction, str):
            if faultfunction not in _PROFILE_NAMES:
                raise ValueError(
                    f"{method}: the argument 'faultfunction' must be 'BaseFault', "
                    "'BaseFault3D' or a version 3 profile mapping"
                )
            return {"type": faultfunction}
        if isinstance(faultfunction, Mapping):
            return _plain(faultfunction)
        raise TypeError(
            f"{method}: the argument 'faultfunction' is not supported by the engine: "
            "give 'BaseFault', 'BaseFault3D' or a version 3 profile mapping"
        )

    def add_unconformity(self, feature: Ref, value: float) -> FeatureHandle:
        """Add an erode unconformity at the base of a group.

        The base of the group becomes `value`. The units whose upper limit is
        at or below `value` are dropped, with a warning. The first unit that
        stays gets the thickness from `value` to its upper limit.

        Parameters
        ----------
        feature : str or FeatureHandle
            The group, a foliation that was added with ``units``.
        value : float
            The value of the unconformity.

        Returns
        -------
        FeatureHandle
            The handle of the unconformity event.

        Raises
        ------
        TypeError
            When an argument has the wrong type.
        ValueError
            When `feature` is not a group, has an erode unconformity already,
            has a ``base_value`` that is not `value`, or no unit stays.
        """
        return self._add_unconformity("add_unconformity", feature, value, erode=True)

    def add_onlap_unconformity(self, feature: Ref, value: float) -> FeatureHandle:
        """Add an onlap unconformity at the top of a group.

        The units whose lower limit is at or above `value` are dropped, with
        a warning. The last unit that stays gets the thickness from its lower
        limit to `value`.

        Parameters
        ----------
        feature : str or FeatureHandle
            The group, a foliation that was added with ``units``.
        value : float
            The value of the unconformity.

        Returns
        -------
        FeatureHandle
            The handle of the unconformity event.

        Raises
        ------
        TypeError
            When an argument has the wrong type.
        ValueError
            When `feature` is not a group, has an onlap unconformity already,
            or no unit stays.
        """
        return self._add_unconformity("add_onlap_unconformity", feature, value, erode=False)

    def _add_unconformity(
        self, method: str, feature: Ref, value: float, *, erode: bool
    ) -> FeatureHandle:
        """Change a group for an erode or an onlap unconformity (D5)."""
        name = _name_of(feature, method, "feature")
        cut = float(_number(value, method, "value"))
        if not math.isfinite(cut):
            raise ValueError(f"{method}: the argument 'value' must be finite")
        group = self._groups.get(name)
        if group is None:
            raise ValueError(
                f"{method}: the feature '{name}' is not a group; give `units` to add_foliation"
            )
        kind = "erode" if erode else "onlap"
        if (group.erode if erode else group.onlap) is not None:
            raise ValueError(f"{method}: the group '{name}' has an {kind} unconformity already")
        if erode and group.base_given and group.base != cut:
            raise ValueError(
                f"{method}: the 'base_value' {group.base} of the group '{name}' "
                f"is not the argument 'value' {cut}"
            )
        event = f"{name}_unconformity" if erode else f"{name}_onlap"
        self._check_name(method, event)
        ranges = group.ranges()
        if erode:
            keep = [i for i, up in enumerate(ranges.upper) if up > cut]
        else:
            keep = [i for i, low in enumerate(ranges.lower) if low < cut]
        if not keep:
            raise ValueError(f"{method}: no unit of the group '{name}' is left for the value {cut}")
        dropped = [ranges.units[i] for i in range(len(ranges.units)) if i not in keep]
        units = [group.units[i] for i in keep]
        if erode:
            if math.isfinite(ranges.upper[keep[0]]):
                units[0]["thickness"] = ranges.upper[keep[0]] - cut
            group.base = cut
            group.erode = event
        else:
            units[-1]["thickness"] = cut - ranges.lower[keep[-1]]
            group.onlap = event
        for unit in dropped:
            self._unit_names.pop(unit, None)
        group.units = units
        self._claim(method, event, "unconformity")
        if dropped:
            warnings.warn(
                f"{method}: the units {', '.join(dropped)} of the group '{name}' "
                f"are dropped for the value {cut}",
                UserWarning,
                stacklevel=3,
            )
        return FeatureHandle(event, "unconformity")

    # --- story 2: folds, domain faults and abutting faults ------------------

    def _last_fold_frame(self, method: str, fold_frame: Ref | None) -> str:
        """Return the fold frame name, or the last fold frame that was added."""
        if fold_frame is not None:
            return _name_of(fold_frame, method, "fold_frame")
        for feature in reversed(self._features):
            if feature.kind in ("fold_frame", "folded_fold_frame"):
                return feature.name
        raise ValueError(
            f"{method}: the argument 'fold_frame' is needed, because no fold frame was added"
        )

    def _add_entry(
        self,
        method: str,
        name: str,
        kind: str,
        data: Table | None,
        fields: Mapping[str, object],
        collected: dict[str, Any],
        user_faults: list[str] | None,
        *,
        auto_faults: bool = False,
        group_units: list[dict[str, Any]] | None = None,
    ) -> FeatureHandle:
        """Add one feature entry of a story 2 kind and return its handle.

        The check of the own rows comes before the claim of the unit names, so
        a failed check leaves the unit names free.
        """
        self._check_name(method, name)
        own = self._read_own(method, name, data)
        if group_units is not None:
            self._claim_units(method, name, group_units)
        self._claim(method, name, kind)
        if own is not None:
            self._own[name] = own
        entry: dict[str, Any] = {"kind": kind, "name": name}
        entry.update(fields)
        if collected:
            entry["settings"] = collected
        if user_faults:
            entry["faults"] = user_faults
        self._features.append(_Feature(name, kind, entry, auto_faults=auto_faults))
        return FeatureHandle(name, kind)

    def add_fold_frame(
        self,
        name: str,
        *,
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        tol: float | None = None,
        buffer: float | None = None,
        faults: Sequence[Ref] | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a fold frame. It adds no history event.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        data : mapping or data frame, optional
            The rows of the feature. They need X, Y and Z.
        interpolatortype : str, optional
            One of FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN.
        nelements : float, optional
            The number of elements.
        tol : float, optional
            The solver tolerance.
        buffer : float, optional
            The buffer of the box.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut the fold frame.
        **settings
            Other settings keys of a fold frame, for example ``regularisation``.

        Returns
        -------
        FeatureHandle
            The handle of the fold frame.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When the name is used, or an argument is not supported.
        """
        method = "add_fold_frame"
        collected = _collect_settings(
            method,
            _FRAME_SETTINGS,
            {
                "interpolatortype": interpolatortype,
                "nelements": nelements,
                "tol": tol,
                "buffer": buffer,
            },
            settings,
            ("data", "faults"),
        )
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        return self._add_entry(method, name, "fold_frame", data, {}, collected, user_faults)

    def add_folded_foliation(
        self,
        name: str,
        *,
        fold_frame: Ref | None = None,
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        buffer: float | None = None,
        svario: bool | None = None,
        tol: float | None = None,
        invert_fold_norm: bool | None = None,
        faults: Sequence[Ref] | None = None,
        units: Sequence[Any] | None = None,
        base_value: float | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a foliation that a fold frame folds.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        fold_frame : str or FeatureHandle, optional
            The fold frame. Default: the last fold frame or folded fold frame
            that was added.
        data : mapping or data frame, optional
            The rows of the feature. They need X, Y and Z.
        interpolatortype : str, optional
            One of FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN.
        nelements : float, optional
            The number of elements.
        buffer : float, optional
            The buffer of the box.
        svario : bool, optional
            Use the fold variogram.
        tol : float, optional
            The solver tolerance.
        invert_fold_norm : bool, optional
            Invert the fold normal.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut the foliation. Default: the faults that are
            added after it, youngest first. Not with ``units``.
        units : sequence of str or mapping, optional
            The units of a group, from the base up. See `add_foliation`. The
            group block names this feature.
        base_value : float, optional
            The base value of a group. It needs ``units``. Default: 0.0.
        **settings
            Other settings keys of a folded foliation, for example
            ``fold_axis`` or ``limb_wl``.

        Returns
        -------
        FeatureHandle
            The handle of the folded foliation.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When there is no fold frame, the name is used, or an argument is
            not supported.
        """
        method = "add_folded_foliation"
        collected = _collect_settings(
            method,
            _FOLDED_FOLIATION_SETTINGS,
            {
                "interpolatortype": interpolatortype,
                "nelements": nelements,
                "buffer": buffer,
                "svario": svario,
                "tol": tol,
                "invert_fold_norm": invert_fold_norm,
            },
            settings,
            ("fold_frame", "data", "faults", "units", "base_value"),
        )
        frame = self._last_fold_frame(method, fold_frame)
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        group_units = None
        if units is not None:
            if faults is not None:
                raise ValueError(
                    f"{method}: the argument 'faults' is not supported by the engine: "
                    "the history gives the faults of a group"
                )
            group_units = self._parse_units(method, units)
        elif base_value is not None:
            raise ValueError(f"{method}: the argument 'base_value' needs 'units'")
        base = 0.0 if base_value is None else float(_number(base_value, method, "base_value"))
        handle = self._add_entry(
            method,
            name,
            "folded_foliation",
            data,
            {"fold_frame": frame},
            collected,
            user_faults,
            auto_faults=group_units is None and faults is None,
            group_units=group_units,
        )
        if group_units is not None:
            self._groups[name] = _Group(
                name, group_units, base, base_value is not None, {}, feature=name
            )
            self._history.append({"kind": "_group", "name": name})
        return handle

    def add_folded_fold_frame(
        self,
        name: str,
        *,
        fold_frame: Ref | None = None,
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        tol: float | None = None,
        faults: Sequence[Ref] | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a fold frame that another fold frame folds. It adds no history event.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        fold_frame : str or FeatureHandle, optional
            The fold frame. Default: the last fold frame or folded fold frame
            that was added.
        data : mapping or data frame, optional
            The rows of the feature. They need X, Y and Z.
        interpolatortype : str, optional
            One of FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN.
        nelements : float, optional
            The number of elements.
        tol : float, optional
            The solver tolerance.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut the feature.
        **settings
            Other settings keys of a folded fold frame, for example
            ``fold_axis`` or ``limb_wl``.

        Returns
        -------
        FeatureHandle
            The handle of the folded fold frame.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When there is no fold frame, the name is used, or an argument is
            not supported.
        """
        method = "add_folded_fold_frame"
        collected = _collect_settings(
            method,
            _FOLDED_FRAME_SETTINGS,
            {"interpolatortype": interpolatortype, "nelements": nelements, "tol": tol},
            settings,
            ("fold_frame", "data", "faults"),
        )
        frame = self._last_fold_frame(method, fold_frame)
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        return self._add_entry(
            method, name, "folded_fold_frame", data, {"fold_frame": frame}, collected, user_faults
        )

    def add_domain_fault(
        self,
        name: str,
        *,
        positive: Sequence[Ref] = (),
        negative: Sequence[Ref] = (),
        data: Table | None = None,
        interpolatortype: str | None = None,
        nelements: float | None = None,
        faults: Sequence[Ref] | None = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add a domain fault at this place of the history.

        Both sides name features that were added before this call.

        Parameters
        ----------
        name : str
            The feature name. It must be new.
        positive : sequence of str or FeatureHandle
            The features on the positive side.
        negative : sequence of str or FeatureHandle
            The features on the negative side.
        data : mapping or data frame, optional
            The rows of the feature. They need X, Y and Z.
        interpolatortype : str, optional
            One of FDI, PLI, P1, P2, P2Fold, DFI, FDI_CN, P1_CN.
        nelements : float, optional
            The number of elements.
        faults : sequence of str or FeatureHandle, optional
            The faults that cut the domain fault.
        **settings
            Other settings keys of a foliation, for example ``regularisation``.

        Returns
        -------
        FeatureHandle
            The handle of the domain fault.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When the name is used, or an argument is not supported.
        """
        method = "add_domain_fault"
        collected = _collect_settings(
            method,
            _FOLIATION_SETTINGS,
            {"interpolatortype": interpolatortype, "nelements": nelements},
            settings,
            ("positive", "negative", "data", "faults"),
        )
        plus = _names_of(positive, method, "positive")
        minus = _names_of(negative, method, "negative")
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        handle = self._add_entry(method, name, "domain_fault", data, {}, collected, user_faults)
        self._history.append(
            {"kind": "domain_fault", "feature": name, "positive": plus, "negative": minus}
        )
        return handle

    def add_abutting_fault(self, fault: Ref, abutting_fault: Ref, *, positive: bool = True) -> None:
        """Let a fault abut another fault. It adds no history event.

        Parameters
        ----------
        fault : str or FeatureHandle
            A fault of this builder.
        abutting_fault : str or FeatureHandle
            The fault that `fault` abuts.
        positive : bool
            True for the positive side of `abutting_fault`, False for the negative side.

        Raises
        ------
        TypeError
            When an argument has the wrong type.
        ValueError
            When `fault` is not a fault of this builder.
        """
        method = "add_abutting_fault"
        name = _name_of(fault, method, "fault")
        other = _name_of(abutting_fault, method, "abutting_fault")
        for feature in self._features:
            if feature.name == name and feature.kind == "fault":
                feature.entry.setdefault("abuts", []).append(
                    {"fault": other, "side": 1 if positive else -1}
                )
                return
        raise ValueError(f"{method}: the argument 'fault' '{name}' is not a fault of this builder")

    # --- story 3: intrusions ------------------------------------------------

    def add_intrusion(
        self,
        name: str,
        host: Ref,
        direction: ArrayLike,
        shape: Mapping[str, object],
        *,
        feature_name: str | None = None,
        colour: str | None = None,
        id: int | None = None,
        data: Table | None = None,
        faults: Sequence[Ref] | None = None,
        truncates: Sequence[Ref] | None = None,
        screening: float | None = None,
        anisotropy: ArrayLike = None,
        **settings: object,
    ) -> FeatureHandle:
        """Add an intrusion: an intrusion feature and an intrusion event.

        Parameters
        ----------
        name : str
            The name of the event. It is also the name of the intrusion unit.
            It must be new.
        host : str or FeatureHandle
            The older group (a foliation added with ``units``) or the older
            fault that the intrusion cuts.
        direction : array_like
            The world direction of frame coordinate 1, 3 numbers.
        shape : mapping
            The shape in the recipe form: ``{"type": "tabular", "centre",
            "length", "width", "thickness"}`` or ``{"type": "ellipsoid",
            "centre", "radii"}``.
        feature_name : str, optional
            The feature name. Default: `name` and ``_feature``.
        colour : str, optional
            The colour of the unit.
        id : int, optional
            The unit id.
        data : mapping or data frame, optional
            The rows of the intrusion unit. They need X, Y and Z. The column
            ``kind`` gives the row kind: ``contact``, ``inside``, ``outside``
            or ``orientation``. The rows get the column ``unit`` (the event
            name) and no ``feature_name``. They replace only the rows of the
            model table that have ``feature_name`` equal to `name`.
        faults : sequence of str or FeatureHandle, optional
            The faults that displace the intrusion. Default: the faults that
            are added after the intrusion, youngest first. An empty sequence
            also gives the engine default: no ``faults`` key is written.
        truncates : sequence of str or FeatureHandle, optional
            The faults that the intrusion cuts. Default: each older fault.
        screening : float, optional
            The screening weight of the residual.
        anisotropy : array_like, optional
            The directional regularisation weights along the coordinates 0,
            1 and 2, 3 numbers.
        **settings
            Other settings keys of an intrusion, for example ``nelements``.

        Returns
        -------
        FeatureHandle
            The handle of the intrusion feature.

        Raises
        ------
        TypeError
            When an argument has the wrong type or is unknown.
        ValueError
            When a name is used, or an argument is not supported.
        """
        method = "add_intrusion"
        collected = _collect_settings(
            method,
            _INTRUSION_SETTINGS,
            {},
            settings,
            ("feature_name", "colour", "id", "data", "faults", "truncates", "screening"),
        )
        host_name = _name_of(host, method, "host")
        if not isinstance(shape, Mapping):
            raise TypeError(f"{method}: the argument 'shape' must be a mapping")
        fields: dict[str, Any] = {
            "host": host_name,
            "direction": _vector3(direction, method, "direction"),
            "shape": _plain(shape),
        }
        if screening is not None:
            fields["screening"] = float(_number(screening, method, "screening"))
        if anisotropy is not None:
            fields["anisotropy"] = _vector3(anisotropy, method, "anisotropy")
        user_faults = None if faults is None else _names_of(faults, method, "faults")
        event: dict[str, Any] = {"kind": "intrusion", "name": name}
        if id is not None:
            if not isinstance(id, (int, np.integer)) or isinstance(id, bool):
                raise TypeError(f"{method}: the argument 'id' must be an int")
            event["id"] = int(id)
        if colour is not None:
            if not isinstance(colour, str):
                raise TypeError(f"{method}: the argument 'colour' must be a str")
            event["colour"] = colour
        if truncates is not None:
            event["truncates"] = _names_of(truncates, method, "truncates")
        if feature_name is not None and not isinstance(feature_name, str):
            raise TypeError(f"{method}: the argument 'feature_name' must be a str")
        feature = f"{name}_feature" if feature_name is None else feature_name
        self._check_name(method, name)
        self._check_name(method, feature)
        if feature == name:
            raise ValueError(f"{method}: the argument 'feature_name' must not be the name")
        own = self._read_own(method, name, data)
        self._claim_units(method, feature, [{"name": name}])
        self._claim(method, feature, "intrusion")
        event["feature"] = feature
        # Order of the keys: kind, name, feature, then the optional keys.
        event = {
            k: event[k]
            for k in ("kind", "name", "feature", "id", "colour", "truncates")
            if k in event
        }
        if own is not None:
            # An intrusion row has the column ``unit`` and no ``feature_name``.
            own.names.remove("feature_name")
            del own.data["feature_name"]
            own.data["unit"] = np.full(len(own), name, dtype=object)
            if "unit" not in own.names:
                own.names.append("unit")
            self._own[name] = own
        self._intrusions[feature] = name
        entry: dict[str, Any] = {"kind": "intrusion", "name": feature}
        entry.update(fields)
        if collected:
            entry["settings"] = collected
        if user_faults:
            entry["faults"] = user_faults
        self._features.append(_Feature(feature, "intrusion", entry, auto_faults=faults is None))
        self._history.append(event)
        return FeatureHandle(feature, "intrusion")

    # --- output -------------------------------------------------------------

    def to_dict(self) -> dict[str, Any]:
        """Return the version 3 recipe mapping.

        Returns
        -------
        dict
            A new deep copy on each call.

        Raises
        ------
        ValueError
            When a row of a group has a value that a group does not allow.
        """
        model: dict[str, Any] = {"bounding_box": copy.deepcopy(self._box)}
        table = merge(self._model_table, self._own, self._group_ranges(), added=self._vectors)
        if table is not None:
            model["data_source"] = {"kind": "inline", "dataframe": inline(table)}
        model["history"] = self._history_events()
        features = []
        for index, feature in enumerate(self._features):
            entry = copy.deepcopy(feature.entry)
            if feature.auto_faults:
                later = [f.name for f in self._features[index + 1 :] if f.kind == "fault"]
                if later:
                    entry["faults"] = later[::-1]
            features.append(entry)
        if features:
            model["features"] = features
        return {"schema": _SCHEMA, "version": _VERSION, "model": model}

    def check(self) -> None:
        """Load the recipe in the engine with no solve.

        Raises
        ------
        EngineError
            The loader error of the engine, which names the feature.
        """
        Model.from_dict(self.to_dict())

    def build(self, *, threads: int = 1) -> Model:
        """Build the model.

        Parameters
        ----------
        threads : int
            The number of threads of the engine.

        Returns
        -------
        Model
            The solved model. One `UserWarning` is given for each warning of
            the update.

        Raises
        ------
        ValueError
            When the builder has no feature.
        EngineError
            The error of the engine loader or solver.
        """
        if self._added == 0:
            raise ValueError("build: the builder has no feature")
        model = Model.from_dict(self.to_dict(), threads=threads)
        report = model.update()
        for text in report.get("warnings", []):
            warnings.warn(str(text), UserWarning, stacklevel=2)
        return model

    def save(self, path: str | os.PathLike[str]) -> None:
        """Save the recipe to a file.

        Parameters
        ----------
        path : str or os.PathLike
            The file. The suffix ``.yaml``, ``.yml`` or ``.json`` gives the format.

        Raises
        ------
        EngineError
            The error of the engine loader or writer.
        """
        Model.from_dict(self.to_dict()).save(path, fields=False)

    # --- display ------------------------------------------------------------

    def _summary(self) -> tuple[int, list[tuple[str, str, str | None]], list[tuple[str, ...]]]:
        """Return the data of the display, computed as `to_dict` does.

        Returns
        -------
        tuple
            The number of table rows, the history items ``(kind, name, group)``
            (oldest first) and the feature items ``(name, kind, method, rows)``
            in call order. An event with no name has the name "".
        """
        model = self.to_dict()["model"]
        source = model.get("data_source")
        columns: list[str] = source["dataframe"]["columns"] if source else []
        data: list[list[Any]] = source["dataframe"]["data"] if source else []

        def column(label: str) -> list[Any]:
            if label not in columns:
                return [None] * len(data)
            index = columns.index(label)
            return [row[index] for row in data]

        feature_names = column("feature_name")
        unit_names = column("unit")
        history: list[tuple[str, str, str | None]] = []
        group: str | None = None
        for event in model["history"]:
            if "group" in event:
                group = event["group"]["name"]
            name = event.get("name", event.get("feature", ""))
            history.append((event["kind"], str(name), group if event["kind"] == "unit" else None))
        entries = {f.name: f.entry for f in self._features}
        features: list[tuple[str, ...]] = []
        for name, kind in self._names.items():
            settings: dict[str, Any] = {}
            if name in entries:
                settings = entries[name].get("settings", {})
            elif name in self._groups:
                settings = self._groups[name].settings
            if name in self._groups:
                units = {u["name"] for u in self._groups[name].units}
                rows = sum(1 for u in unit_names if u in units)
            elif name in self._intrusions:
                rows = sum(1 for u in unit_names if u == self._intrusions[name])
            else:
                rows = sum(1 for n in feature_names if n == name)
            method = str(settings.get("interpolatortype", "engine default"))
            features.append((name, kind, method, str(rows)))
        return len(data), history, features

    def __repr__(self) -> str:
        """Return the box, the history and the features as text."""
        box = self._box
        total, history, features = self._summary()
        lines = [
            (
                f"RecipeBuilder: box {tuple(box['origin'])} to {tuple(box['maximum'])}, "
                f"nsteps {tuple(box['nsteps'])}, {total} table rows"
            ),
            "History (oldest first):",
        ]
        for index, (kind, name, group) in enumerate(history, start=1):
            suffix = f" (group {group})" if group is not None else ""
            lines.append(f"  {index}. {kind} {name}".rstrip() + suffix)
        lines.append("Features:")
        lines.extend(f"  {n}  {k}  {m}  {r} rows" for n, k, m, r in features)
        return "\n".join(lines)

    def _repr_html_(self) -> str:
        """Return the box, the history and the features as HTML."""
        box = self._box
        total, history, features = self._summary()

        def cell(tag: str, text: object) -> str:
            return f"<{tag}>{html.escape(str(text))}</{tag}>"

        box_rows = [
            ("origin", tuple(box["origin"])),
            ("maximum", tuple(box["maximum"])),
            ("nsteps", tuple(box["nsteps"])),
            ("table rows", total),
        ]
        parts = ["<div><b>RecipeBuilder</b>", "<table>"]
        parts.extend(f"<tr>{cell('th', k)}{cell('td', v)}</tr>" for k, v in box_rows)
        parts.extend(["</table>", "<p>History (oldest first):</p>", "<ol>"])
        for kind, name, group in history:
            suffix = f" (group {group})" if group is not None else ""
            parts.append(cell("li", f"{kind} {name}".rstrip() + suffix))
        parts.extend(["</ol>", "<p>Features:</p>", "<table>"])
        parts.append("<tr>" + "".join(cell("th", h) for h in _DISPLAY_HEADER) + "</tr>")
        for row in features:
            parts.append("<tr>" + "".join(cell("td", v) for v in row) + "</tr>")
        parts.extend(["</table>", "</div>"])
        return "\n".join(parts)
