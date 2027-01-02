"""Copied from geoviewer tools/model_pack at commit 84158cc3 (see ../README.md).

Builders that make the protocol frames for each object type."""

from dataclasses import dataclass

import numpy as np

from . import frames

PROTOCOL_VERSION = {"major": 1, "minor": 24}

# The buffer type of each array data type and the numpy type of its values.
_NUMERIC = {
    "float": ("f32", "<f4"),
    "integer": ("i32", "<i4"),
    "referenced": ("u32", "<u4"),
    "boolean": ("u8", "u1"),
}


@dataclass
class Built:
    """The frames and the manifest entry of one object."""

    frames: list[bytes]
    entry: dict


def _buffer(name: str, dtype: str, array: np.ndarray) -> tuple[dict, bytes]:
    """Return the buffer description and the little-endian bytes of an array."""
    info = {"name": name, "dtype": dtype, "shape": list(array.shape)}
    return info, array.tobytes()


def _offset_vertices(vertices, origin, dtype="f32") -> np.ndarray:
    """Return the vertices as offsets from the pack origin.

    The subtraction is in float64. The result is cast to f32 only for `f32`.
    """
    true = np.asarray(vertices, dtype=np.float64).reshape(-1, 3)
    offsets = true - np.asarray(origin, dtype=np.float64)
    return offsets.astype("<f8" if dtype == "f64" else "<f4")


def _bounds(vertices) -> list[float] | None:
    """Return [minx, miny, minz, maxx, maxy, maxz] of true vertices."""
    true = np.asarray(vertices, dtype=np.float64).reshape(-1, 3)
    true = true[np.isfinite(true).all(axis=1)]
    if len(true) == 0:
        return None
    return [float(v) for v in (*true.min(axis=0), *true.max(axis=0))]


def _array_parts(name: str, spec: dict) -> tuple[dict, list[tuple[dict, bytes]], dict]:
    """Return the data entry, the buffers and the manifest entry of one array."""
    data_type = spec["data_type"]
    values = spec["values"]
    offsets = None
    buffers = []
    if data_type == "text":
        encoded = [str(v).encode("utf-8") for v in values]
        positions = np.cumsum([0] + [len(e) for e in encoded]).astype("<u4")
        offsets = f"{spec['buffer']}_offsets"
        buffers.append(_buffer(spec["buffer"], "u8", np.frombuffer(b"".join(encoded), "u1")))
        buffers.append(_buffer(offsets, "u32", positions))
    else:
        dtype, numpy_type = _NUMERIC[data_type]
        buffers.append(_buffer(spec["buffer"], dtype, np.asarray(values).astype(numpy_type)))
    data = {
        "id": spec["id"],
        "name": name,
        "association": spec["association"],
        "data_type": data_type,
        "buffer": spec["buffer"],
        "offsets": offsets,
        "value_map": spec.get("value_map"),
        "colour_map": spec.get("colour_map"),
    }
    entry = {
        "id": spec["id"],
        "name": name,
        "type": data_type,
        "association": spec["association"],
        "unit": spec.get("unit"),
        "log_set": spec.get("log_set"),
    }
    entry["min"] = None
    entry["max"] = None
    if data_type != "text":
        numbers = np.asarray(values, dtype=np.float64)
        finite = numbers[np.isfinite(numbers)]
        if len(finite):
            entry["min"] = float(finite.min())
            entry["max"] = float(finite.max())
    return data, buffers, entry


def _check_length(name: str, spec: dict, counts: dict) -> None:
    """Raise ValueError when the array length does not fit its association."""
    expected = counts.get(spec["association"])
    if expected is not None and len(spec["values"]) != expected:
        raise ValueError(f"array {name!r} has {len(spec['values'])} values, expected {expected}")


def _check_indices(key: str, array: np.ndarray, vertex_count: int) -> None:
    """Raise ValueError for an index that is negative or not below the vertex count."""
    if array.size and (array.min() < 0 or array.max() >= vertex_count):
        raise ValueError(f"{key} has a vertex index outside 0..{vertex_count}")


def _build(
    object_id,
    object_type,
    name,
    geometry,
    vertices,
    origin,
    parent,
    revision,
    edit,
    arrays,
    *,
    params=None,
    vertex_dtype="f32",
    counts=None,
    bounds=None,
    volume=False,
    property_groups=None,
) -> Built:
    """Make one upsert frame. `geometry` is a list of (key, dtype, array).

    `params` are the object parameters. `vertex_dtype` is `f32` or `f64`.
    `counts` set the array lengths for the associations that the geometry
    does not give. `bounds` replace the bounds of the vertices.
    """
    buffers = []
    geometry_names = {}
    counts = {"object": 1, **(counts or {})}
    vertex_count = 0
    if vertices is not None:
        geometry_names["vertices"] = "v"
        offsets = _offset_vertices(vertices, origin, vertex_dtype)
        vertex_count = len(offsets)
        counts["vertex"] = vertex_count
        buffers.append(_buffer("v", vertex_dtype, offsets))
    for key, dtype, array in geometry:
        raw = np.asarray(array)
        _check_indices(key, raw, vertex_count)
        counts["cell"] = len(raw)
        geometry_names[key] = key[0]
        buffers.append(_buffer(key[0], dtype, raw.astype("<u4")))
    reserved = {info["name"] for info, _ in buffers}
    data = []
    entries = []
    for array_name, spec in (arrays or {}).items():
        _check_length(array_name, spec, counts)
        item, item_buffers, entry = _array_parts(array_name, spec)
        for info, _ in item_buffers:
            if info["name"] in reserved:
                raise ValueError(f"buffer name {info['name']!r} is used twice")
            reserved.add(info["name"])
        data.append(item)
        buffers.extend(item_buffers)
        entries.append(entry)
    header = {
        "version": dict(PROTOCOL_VERSION),
        "type": "scene.upsert",
        "id": object_id,
        "object_type": object_type,
        "name": name,
        "parent": parent,
        "revision": revision,
        "edit": list(edit),
        "replaces": None,
        "geometry": geometry_names,
        "params": params or {},
        "data": data,
        "property_groups": property_groups or [],
        "drape": None,
        "style": {},
        "buffers": [info for info, _ in buffers],
    }
    frame = frames.encode_frame(header, [raw for _, raw in buffers])
    entry = {
        "id": object_id,
        "name": name,
        "type": object_type,
        "group": parent,
        "volume": volume,
        "arrays": entries,
        "log_sets": [],
    }
    if bounds is None and vertices is not None:
        bounds = _bounds(vertices)
    if bounds is not None:
        entry["bounds"] = bounds
    return Built([frame], entry)


def build_group(object_id, name, *, origin, parent, revision, edit, arrays) -> Built:
    """Build a group object. It has no geometry."""
    return _build(object_id, "Group", name, [], None, origin, parent, revision, edit, arrays)


def build_points(object_id, name, vertices, *, origin, parent, revision, edit, arrays) -> Built:
    """Build a point set."""
    return _build(object_id, "Points", name, [], vertices, origin, parent, revision, edit, arrays)


def build_curve(
    object_id, name, vertices, segments, *, origin, parent, revision, edit, arrays
) -> Built:
    """Build a curve. Each segment has two vertex indices."""
    geometry = [("segments", "u32", segments)]
    return _build(
        object_id,
        "Curve",
        name,
        geometry,
        vertices,
        origin,
        parent,
        revision,
        edit,
        arrays,
    )


def build_surface(
    object_id, name, vertices, triangles, *, origin, parent, revision, edit, arrays
) -> Built:
    """Build a surface. Each triangle has three vertex indices."""
    geometry = [("triangles", "u32", triangles)]
    return _build(
        object_id,
        "Surface",
        name,
        geometry,
        vertices,
        origin,
        parent,
        revision,
        edit,
        arrays,
    )


def build_block_model(
    object_id,
    name,
    *,
    corner,
    cell_sizes,
    cells,
    origin,
    parent,
    revision,
    edit,
    arrays,
) -> Built:
    """Build a block model. `corner` is the true origin of the model.

    Vertex arrays have (nx+1)(ny+1)(nz+1) values. Cell arrays have nx*ny*nz.
    """
    nx, ny, nz = (int(c) for c in cells)
    offset = np.asarray(corner, dtype=np.float64) - np.asarray(origin, dtype=np.float64)
    sizes = np.asarray(cell_sizes, dtype=np.float64)
    true = np.asarray(corner, dtype=np.float64)
    far = true + np.array([nx, ny, nz]) * sizes
    params = {
        "origin": [float(v) for v in offset],
        "cell_sizes": [float(v) for v in sizes],
        "cells": [float(nx), float(ny), float(nz)],
    }
    counts = {"vertex": (nx + 1) * (ny + 1) * (nz + 1), "cell": nx * ny * nz}
    bounds = [float(v) for v in (*true, *far)]
    return _build(
        object_id,
        "BlockModel",
        name,
        [],
        None,
        origin,
        parent,
        revision,
        edit,
        arrays,
        params=params,
        counts=counts,
        bounds=bounds,
        volume=True,
    )


def build_structured_grid(
    object_id, name, dimensions, vertices, *, origin, parent, revision, edit, arrays
) -> Built:
    """Build a structured grid. The i index of the vertices runs fastest."""
    ni, nj, nk = (int(d) for d in dimensions)
    if min(ni, nj, nk) < 2:
        raise ValueError(f"each dimension must be 2 or more, got {[ni, nj, nk]}")
    if len(np.asarray(vertices).reshape(-1, 3)) != ni * nj * nk:
        raise ValueError(f"vertices do not fit the dimensions {[ni, nj, nk]}")
    params = {"dimensions": [float(ni), float(nj), float(nk)]}
    counts = {"cell": max(ni - 1, 0) * max(nj - 1, 0) * max(nk - 1, 0)}
    return _build(
        object_id,
        "StructuredGrid",
        name,
        [],
        vertices,
        origin,
        parent,
        revision,
        edit,
        arrays,
        params=params,
        vertex_dtype="f64",
        counts=counts,
        volume=True,
    )


def build_tetra_mesh(
    object_id, name, vertices, tetrahedra, *, origin, parent, revision, edit, arrays
) -> Built:
    """Build a tetra mesh. Each tetrahedron has four vertex indices."""
    geometry = [("tetrahedra", "u32", tetrahedra)]
    return _build(
        object_id,
        "TetraMesh",
        name,
        geometry,
        vertices,
        origin,
        parent,
        revision,
        edit,
        arrays,
        volume=True,
    )


def build_orientations(
    object_id,
    name,
    points,
    *,
    dip=None,
    dip_direction=None,
    trend=None,
    plunge=None,
    polarity=None,
    group_id,
    group_name,
    origin,
    parent,
    revision,
    edit,
) -> Built:
    """Build points with one orientation or one lineation group.

    Give `dip` and `dip_direction` (degrees) for planes, or `trend` and
    `plunge` for lines. The optional `polarity` is for planes only. Its
    values are 1, 0 or -1.
    """
    planes = dip is not None or dip_direction is not None
    lines = trend is not None or plunge is not None
    if planes == lines:
        raise ValueError("give dip and dip_direction, or trend and plunge")
    if planes:
        roles = [("dip_direction", "Dip direction", dip_direction), ("dip", "Dip", dip)]
        if polarity is not None:
            roles.append(("polarity", "Polarity", polarity))
        role = "orientation"
    else:
        if polarity is not None:
            raise ValueError("polarity is for planes only")
        roles = [("trend", "Trend", trend), ("plunge", "Plunge", plunge)]
        role = "lineation"
    arrays = {}
    for key, label, values in roles:
        if values is None:
            raise ValueError(f"the member {key!r} is missing")
        arrays[label] = {
            "id": key,
            "buffer": key,
            "association": "vertex",
            "data_type": "integer" if key == "polarity" else "float",
            "values": values,
        }
    group = {
        "id": group_id,
        "name": group_name,
        "role": role,
        "members": [{"role": key, "data": key} for key, _, _ in roles],
    }
    return _build(
        object_id,
        "Points",
        name,
        [],
        points,
        origin,
        parent,
        revision,
        edit,
        arrays,
        property_groups=[group],
    )


def _columns(table) -> dict:
    """Return a table as a dict of numpy arrays. Accept a pandas DataFrame or a dict."""
    try:
        import pandas
    except ImportError:
        pandas = None
    if pandas is not None and isinstance(table, pandas.DataFrame):
        return {str(key): table[key].to_numpy() for key in table.columns}
    return {key: np.asarray(values) for key, values in table.items()}


def _rows_by_hole(table: dict, hole_ids: list, what: str) -> dict:
    """Return the row numbers of each hole id. Raise ValueError for an unknown id."""
    rows = {hole: [] for hole in hole_ids}
    for number, hole in enumerate(table["id"]):
        hole = str(hole)
        if hole not in rows:
            raise ValueError(f"{what} has the unknown hole id {hole!r}")
        rows[hole].append(number)
    return rows


def _same_positions(name: str, hole: str, found: np.ndarray, first: np.ndarray):
    """Raise ValueError when the log sets of one hole use different positions."""
    if not np.array_equal(found, first):
        raise ValueError(
            f"log set {name!r} of hole {hole!r} has other positions than the first log set"
        )


def build_drillholes(
    *,
    collars,
    surveys,
    intervals=None,
    samples=None,
    origin,
    parent,
    revision,
    edit=(),
) -> list[Built]:
    """Build drillholes with logs. Make one Built (frame and entry) for each hole.

    `collars` has the columns id, x, y, z and the optional end_depth.
    `surveys` has id, depth, dip and azimuth. `intervals` is a dict of log
    set name to a table with id, from, to and value. `samples` is the same
    with depth. All interval log sets of one hole must have the same from
    and to values, and all sample log sets the same depths, because the
    object has one interval buffer and one sample buffer. Each manifest entry
    has the id of its hole and only the log sets and arrays of that hole.
    The collar is written as a true coordinate (not offset by `origin`). As in the
    Rust packer, a drillhole entry has no bounds.
    """
    collars = _columns(collars)
    surveys = _columns(surveys)
    intervals = {name: _columns(t) for name, t in (intervals or {}).items()}
    samples = {name: _columns(t) for name, t in (samples or {}).items()}
    hole_ids = [str(hole) for hole in collars["id"]]
    if not hole_ids:
        raise ValueError("collars has no hole")
    if len(set(hole_ids)) != len(hole_ids):
        raise ValueError("collars has a hole id that is used twice")
    if set(intervals) & set(samples):
        raise ValueError("a log set name is used for an interval and a sample log")
    # The collar is a true coordinate. The core of the viewer subtracts the scene
    # origin itself (`scene.rs`, Drillhole), so the packer must not subtract it first.
    positions = np.column_stack([np.asarray(collars[k], dtype=np.float64) for k in ("x", "y", "z")])
    survey_rows = _rows_by_hole(surveys, hole_ids, "surveys")
    interval_rows = {
        name: _rows_by_hole(t, hole_ids, f"log set {name!r}") for name, t in intervals.items()
    }
    sample_rows = {
        name: _rows_by_hole(t, hole_ids, f"log set {name!r}") for name, t in samples.items()
    }
    out = []
    for index, hole in enumerate(hole_ids):
        rows = np.array(survey_rows[hole], dtype=int)
        if len(rows) == 0:
            raise ValueError(f"hole {hole!r} has no survey row")
        order = rows[np.argsort(np.asarray(surveys["depth"], dtype=float)[rows], kind="stable")]
        survey = np.column_stack(
            [np.asarray(surveys[k], dtype=np.float64)[order] for k in ("depth", "azimuth", "dip")]
        )
        buffers = [
            _buffer("c", "f64", positions[index].astype("<f8")),
            _buffer("s", "f64", survey.astype("<f8")),
        ]
        geometry = {"collar": "c", "survey": "s"}
        data = []
        entries = []
        log_sets = []
        first = None
        for name, table in intervals.items():
            at = np.array(interval_rows[name][hole], dtype=int)
            if len(at) == 0:
                continue
            bounds = np.column_stack(
                [np.asarray(table[k], dtype=np.float64)[at] for k in ("from", "to")]
            )
            if first is None:
                first = bounds
                buffers.append(_buffer("i", "f64", bounds.astype("<f8")))
                geometry["intervals"] = "i"
            _same_positions(name, hole, bounds, first)
            item, item_buffers, entry = _array_parts(name, _log_spec(name, "interval", table, at))
            item["log_set"] = name
            entry["log_set"] = name
            data.append(item)
            entries.append(entry)
            log_sets.append({"name": name, "kind": "interval"})
            buffers.extend(item_buffers)
        if first is None:
            buffers.append(_buffer("i", "f64", np.zeros((0, 2), dtype="<f8")))
            geometry["intervals"] = "i"
        first = None
        for name, table in samples.items():
            at = np.array(sample_rows[name][hole], dtype=int)
            if len(at) == 0:
                continue
            depth = np.asarray(table["depth"], dtype=np.float64)[at]
            if first is None:
                first = depth
                buffers.append(_buffer("sm", "f64", depth.astype("<f8")))
                geometry["samples"] = "sm"
            _same_positions(name, hole, depth, first)
            item, item_buffers, entry = _array_parts(name, _log_spec(name, "sample", table, at))
            item["log_set"] = name
            entry["log_set"] = name
            data.append(item)
            entries.append(entry)
            log_sets.append({"name": name, "kind": "sample"})
            buffers.extend(item_buffers)
        params = {}
        if "end_depth" in collars:
            end = float(collars["end_depth"][index])
            if np.isfinite(end):
                params["end_of_hole"] = [end]
        header = {
            "version": dict(PROTOCOL_VERSION),
            "type": "scene.upsert",
            "id": hole,
            "object_type": "Drillhole",
            "name": hole,
            "parent": parent,
            "revision": revision,
            "edit": list(edit),
            "replaces": None,
            "geometry": geometry,
            "params": params,
            "log_sets": log_sets,
            "data": data,
            "property_groups": [],
            "drape": None,
            "style": {},
            "buffers": [info for info, _ in buffers],
        }
        frame = frames.encode_frame(header, [raw for _, raw in buffers])
        entry = {
            "id": hole,
            "name": hole,
            "type": "Drillhole",
            "group": parent,
            "volume": False,
            "log_sets": [{"id": s["name"], **s} for s in log_sets],
            "arrays": entries,
        }
        out.append(Built([frame], entry))
    return out


def _log_spec(name: str, kind: str, table: dict, rows: np.ndarray) -> dict:
    """Return the array spec of the value column of one log set."""
    return {
        "id": name,
        "buffer": f"d_{name}",
        "association": kind,
        "data_type": "float",
        "values": np.asarray(table["value"], dtype=np.float64)[rows],
    }
