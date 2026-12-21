"""Table helpers of the recipe builder.

A table is a copy of the user data, stored column by column in numpy arrays.
The module reads user tables, merges them with the model table, applies the
group rows rule and writes the inline table of the version 3 recipe.
"""

from __future__ import annotations

import math
import warnings
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field

import numpy as np

from .loop_model_core import _check_table_columns

# Columns that give a vector row for a group.
_VECTOR_COLUMNS = ("vx", "vy", "vz", "vector_type")
# Columns that a group row can not have.
_FORBIDDEN_COLUMNS = ("tangent", "interface", "l", "u", "pair_id")


@dataclass
class GroupRanges:
    """The units of one group and the value range of each unit.

    Attributes
    ----------
    units : list of str
        Unit names, from the base up.
    lower : list of float
        Lower limit of each unit (included).
    upper : list of float
        Upper limit of each unit (not included). It can be infinite.
    """

    units: list[str] = field(default_factory=list)
    lower: list[float] = field(default_factory=list)
    upper: list[float] = field(default_factory=list)


class _Columns:
    """A copy of a table: column name -> 1D numpy array.

    Attributes
    ----------
    names : list of str
        Column names, in order.
    data : dict of str to numpy.ndarray
        The columns. A column is float64 (empty cell is NaN), int, bool or
        object (empty cell is None).
    """

    def __init__(self, names: list[str], data: dict[str, np.ndarray]) -> None:
        self.names = names
        self.data = data

    def __len__(self) -> int:
        """Return the number of rows."""
        if not self.names:
            return 0
        return len(self.data[self.names[0]])


def _is_number(value: object) -> bool:
    """Return True when `value` is None or a number that is not a bool."""
    if value is None:
        return True
    if isinstance(value, (bool, np.bool_)):
        return False
    return isinstance(value, (int, float, np.number))


def _normalise(values: object) -> np.ndarray:
    """Copy one column to a 1D array of float, int, bool or object.

    Parameters
    ----------
    values : object
        A sequence, numpy array or pandas column.

    Returns
    -------
    numpy.ndarray
        A new array. Text is stored as Python str in an object array.
    """
    arr = np.array(np.asarray(values), copy=True)
    kind = arr.dtype.kind
    if kind == "f":
        return arr.astype(np.float64)
    if kind in "iub":
        return arr
    arr = arr.astype(object)
    if all(_is_number(v) for v in arr):
        return arr.astype(np.float64)
    return arr


def read_table(table: object, method: str, argument: str, required: Sequence[str]) -> _Columns:
    """Read a user table and copy it.

    Parameters
    ----------
    table : mapping or object with ``columns``
        A column mapping, or a pandas-like data frame (found by duck type).
    method : str
        Name of the builder method, for the error text.
    argument : str
        Name of the argument, for the error text.
    required : sequence of str
        Columns that the table must have.

    Returns
    -------
    _Columns
        A copy of the table.

    Raises
    ------
    ValueError
        When a required column is missing or the columns differ in length.
    DataError
        When the table has a column of the version 2 (FR-013).
    TypeError
        When `table` is not a mapping and has no ``columns``.
    """
    if hasattr(table, "columns") and not isinstance(table, Mapping):
        names = [str(n) for n in table.columns]  # type: ignore[attr-defined]
        raw = {str(n): table[n] for n in table.columns}  # type: ignore[index,attr-defined]
    elif isinstance(table, Mapping):
        names = [str(n) for n in table]
        raw = {str(k): v for k, v in table.items()}
    else:
        raise TypeError(
            f"{method}: the argument '{argument}' must be a column mapping " "or a data frame"
        )
    _check_table_columns(names)
    missing = [c for c in required if c not in raw]
    if missing:
        raise ValueError(
            f"{method}: the argument '{argument}' has no column(s) " + ", ".join(missing)
        )
    data = {n: _normalise(raw[n]) for n in names}
    lengths = {len(a) for a in data.values()}
    if len(lengths) > 1:
        raise ValueError(f"{method}: the argument '{argument}' has columns of different length")
    return _Columns(names, data)


def _empty_mask(arr: np.ndarray) -> np.ndarray:
    """Return a bool array: True where a cell is empty (NaN, None or "")."""
    if arr.dtype.kind == "f":
        return np.isnan(arr)
    if arr.dtype.kind in "iub":
        return np.zeros(len(arr), dtype=bool)
    return np.fromiter(
        (v is None or v == "" or (isinstance(v, float) and math.isnan(v)) for v in arr),
        dtype=bool,
        count=len(arr),
    )


def dropped_rows(model: _Columns | None, name: str) -> int:
    """Count the model rows whose ``feature_name`` is `name`.

    Parameters
    ----------
    model : _Columns or None
        The model table.
    name : str
        Feature name.

    Returns
    -------
    int
        Number of rows. It is 0 when there is no model table.
    """
    if model is None or "feature_name" not in model.data:
        return 0
    col = model.data["feature_name"]
    return sum(1 for v in col if isinstance(v, str) and v == name)


def _stack(parts: list[np.ndarray | None], lengths: list[int]) -> np.ndarray:
    """Join column parts. A part that is None is a missing column (empty cells)."""
    present = [p for p in parts if p is not None]
    kinds = {p.dtype.kind for p in present}
    has_missing = len(present) < len(parts)
    if kinds <= {"f"}:
        return np.concatenate(
            [p if p is not None else np.full(n, np.nan) for p, n in zip(parts, lengths)]
        )
    if not has_missing and (kinds <= {"i", "u", "f"} or kinds == {"b"}):
        return np.concatenate(present)
    return np.concatenate(
        [
            p.astype(object) if p is not None else np.full(n, None, dtype=object)
            for p, n in zip(parts, lengths)
        ]
    )


def _concat(tables: list[_Columns]) -> _Columns:
    """Join tables below each other. The columns are the union of all columns."""
    names: list[str] = []
    for t in tables:
        for n in t.names:
            if n not in names:
                names.append(n)
    lengths = [len(t) for t in tables]
    data = {n: _stack([t.data.get(n) for t in tables], lengths) for n in names}
    return _Columns(names, data)


def _take(cols: _Columns, index: np.ndarray) -> _Columns:
    """Return the rows `index` of `cols` as a new table."""
    return _Columns(list(cols.names), {n: a[index] for n, a in cols.data.items()})


def _blank(arr: np.ndarray, mask: np.ndarray) -> np.ndarray:
    """Return `arr` with the cells where `mask` is True made empty."""
    if arr.dtype.kind != "f":
        arr = arr.astype(object)
        arr[mask] = None
    else:
        arr = arr.copy()
        arr[mask] = np.nan
    return arr


def _keep_old(old: np.ndarray, new: np.ndarray) -> np.ndarray:
    """Return `new`, but keep each cell of `old` that is not empty."""
    keep = ~_empty_mask(old)
    out = np.array(new, dtype=object)
    out[keep] = old.astype(object)[keep]
    return out


def _group_rows(table: _Columns, groups: Mapping[str, GroupRanges]) -> _Columns:
    """Change the rows of the groups (rule R8) and add ``unit`` and ``kind``."""
    n = len(table)
    names = table.data.get("feature_name")
    if names is None:
        names = np.full(n, None, dtype=object)
    in_group = np.fromiter((isinstance(v, str) and v in groups for v in names), dtype=bool, count=n)
    empty = {c: _empty_mask(a) for c, a in table.data.items()}
    for column in _FORBIDDEN_COLUMNS:
        if column in empty and (~empty[column])[in_group].any():
            raise ValueError(f"group row: the column '{column}' is not allowed in a row of a group")
    has_val = np.zeros(n, dtype=bool)
    if "val" in empty:
        has_val = ~empty["val"] & in_group
    has_vec = np.zeros(n, dtype=bool)
    for column in _VECTOR_COLUMNS:
        if column in empty:
            has_vec |= ~empty[column]
    has_vec &= in_group
    drop = in_group & ~has_val & ~has_vec
    if drop.any():
        counts: dict[str, int] = {}
        for v in names[drop]:
            counts[v] = counts.get(v, 0) + 1
        for feature, count in counts.items():
            warnings.warn(
                f"the feature '{feature}' has {count} row(s) with no val and no "
                "vector value; the rows are dropped",
                UserWarning,
                stacklevel=2,
            )
    # Unit of each value row. An existing cell of the table is kept.
    unit = np.full(n, None, dtype=object)
    old_unit = table.data.get("unit")
    old_kind = table.data.get("kind")
    val = np.full(n, np.nan)
    if "val" in table.data and has_val.any():
        val = np.asarray(table.data["val"], dtype=float)
    for group, ranges in groups.items():
        rows = (names == group) & in_group
        if not rows.any() or not ranges.units:
            continue
        unit[rows] = ranges.units[0]
        assigned = np.zeros(n, dtype=bool)
        for k, name in enumerate(ranges.units):
            hit = rows & has_val & ~assigned & (val >= ranges.lower[k]) & (val < ranges.upper[k])
            unit[hit] = name
            assigned |= hit
    value_rows = np.flatnonzero(has_val)
    vector_rows = np.flatnonzero(has_vec)
    keep_rows = np.flatnonzero(~in_group)
    index = np.concatenate([keep_rows, value_rows, vector_rows])
    kind = np.concatenate(
        [
            np.full(len(keep_rows), None, dtype=object),
            np.full(len(value_rows), "value", dtype=object),
            np.full(len(vector_rows), "orientation", dtype=object),
        ]
    )
    order = np.argsort(index, kind="stable")
    index = index[order]
    kind = kind[order]
    out = _take(table, index)
    out_unit = unit[index]
    is_value = kind == "value"
    is_vector = kind == "orientation"
    out_unit[is_vector] = np.array(
        [groups[g].units[0] if groups[g].units else None for g in names[index][is_vector]],
        dtype=object,
    )
    for column in out.names:
        if column == "val":
            out.data[column] = _blank(out.data[column], is_vector)
        elif column in _VECTOR_COLUMNS:
            out.data[column] = _blank(out.data[column], is_value)
    if "feature_name" not in out.data:
        out.names.append("feature_name")
        out.data["feature_name"] = np.full(len(out), None, dtype=object)
    out.data["feature_name"] = _blank(out.data["feature_name"], is_value | is_vector)
    if old_unit is not None:
        out_unit = _keep_old(old_unit[index], out_unit)
    if old_kind is not None:
        kind = _keep_old(old_kind[index], kind)
    for column, values in (("unit", out_unit), ("kind", kind)):
        if column not in out.names:
            out.names.append(column)
        out.data[column] = values
    return out


def merge(
    model: _Columns | None,
    own: Mapping[str, _Columns],
    groups: Mapping[str, GroupRanges],
    added: Sequence[_Columns] = (),
) -> _Columns | None:
    """Merge the model table, the rows of the features and the group rows.

    The model rows whose ``feature_name`` has own rows are dropped. The own
    rows are appended. The vector rows of the setters follow them, in the
    call order. The own rows never drop them. The columns are the union of all columns, and a missing
    cell is empty. The rows of a group change by rule R8.

    Parameters
    ----------
    model : _Columns or None
        The model table.
    own : mapping of str to _Columns
        Rows given with a feature, by feature name.
    groups : mapping of str to GroupRanges
        The groups, by feature name.
    added : sequence of _Columns
        The vector rows of the setters, in the call order.

    Returns
    -------
    _Columns or None
        The merged table, or None when there are no rows.

    Raises
    ------
    ValueError
        When a group row has a value in a column that a group does not allow.
    """
    tables: list[_Columns] = []
    if model is not None:
        if own and "feature_name" in model.data:
            names = model.data["feature_name"]
            keep = np.fromiter(
                (not (isinstance(v, str) and v in own) for v in names),
                dtype=bool,
                count=len(names),
            )
            model = _take(model, np.flatnonzero(keep))
        tables.append(model)
    tables.extend(own.values())
    tables.extend(added)
    tables = [t for t in tables if t.names]
    if not tables:
        return None
    result = _concat(tables)
    if groups:
        result = _group_rows(result, groups)
    if len(result) == 0:
        return None
    return result


def _cells(arr: np.ndarray) -> list:
    """Return the cells of a column as Python values (empty cell is None)."""
    kind = arr.dtype.kind
    if kind == "f":
        cells = arr.tolist()
        for i in np.flatnonzero(np.isnan(arr)):
            cells[i] = None
        return cells
    if kind in "iub":
        return arr.tolist()
    cells = []
    for v in arr:
        if isinstance(v, np.generic):
            v = v.item()
        if v is None or (isinstance(v, float) and math.isnan(v)):
            v = None
        cells.append(v)
    return cells


def inline(columns: _Columns) -> dict[str, object]:
    """Write a table as the inline table of a version 3 recipe.

    Parameters
    ----------
    columns : _Columns
        The table.

    Returns
    -------
    dict
        ``{"columns": [...], "data": [[...]]}``. An empty cell is None.
        No value is rounded.
    """
    cells = [_cells(columns.data[n]) for n in columns.names]
    return {
        "columns": list(columns.names),
        "data": [list(row) for row in zip(*cells)],
    }
