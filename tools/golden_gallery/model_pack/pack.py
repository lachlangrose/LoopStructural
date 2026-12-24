"""Copied from geoviewer tools/model_pack at commit 84158cc3 (see ../README.md).

The ModelPack class: collect objects and write one HTML file."""

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from . import assemble, frames, manifest, objects

GROUP_ROOT = "group/root"
# Field values of the hello frame, copied from fixtures/protocol/rust/hello.bin.
APPLICATION = {"name": "example-client", "version": "0.3.1"}


@dataclass
class PackResult:
    """The files that write_html made, and the warnings."""

    html: Path
    side: Path | None
    warnings: list[str]


class ModelPack:
    def __init__(self, title: str, crs: str = "EPSG:0", origin=(0.0, 0.0, 0.0)):
        self.title = title
        self.crs = crs
        self.origin = [float(v) for v in origin]
        self._built: list[objects.Built] = []
        self._ids: set[str] = set()
        self._views: list[dict] = []

    def _check_parent(self, parent):
        """Return the parent id. An object without a parent goes in the root group."""
        if parent is None:
            return GROUP_ROOT
        if parent != GROUP_ROOT and parent not in self._ids:
            raise ValueError(f"unknown parent {parent!r}: add the group first")
        return parent

    def _claim(self, object_id: str) -> None:
        """Reserve an id. Raise ValueError if it is in use."""
        if object_id in self._ids or object_id == GROUP_ROOT:
            raise ValueError(f"the id {object_id!r} is used twice")
        self._ids.add(object_id)

    def _common(self, object_id, parent) -> dict:
        """Check the id and the parent. Return the shared builder arguments."""
        parent = self._check_parent(parent)
        self._claim(object_id)
        return {"origin": self.origin, "parent": parent, "revision": 1, "edit": []}

    def add_group(self, id: str, name: str, parent: str | None = None) -> None:
        common = self._common(id, parent)
        self._built.append(objects.build_group(id, name, arrays={}, **common))

    def add_points(self, id, name, vertices, *, arrays=None, parent=None) -> None:
        common = self._common(id, parent)
        arrays = _arrays(arrays, {"vertex": len(_rows(vertices))})
        self._built.append(objects.build_points(id, name, vertices, arrays=arrays, **common))

    def add_curve(self, id, name, vertices, segments, *, arrays=None, parent=None) -> None:
        common = self._common(id, parent)
        counts = {"vertex": len(_rows(vertices)), "cell": len(np.asarray(segments))}
        self._built.append(
            objects.build_curve(
                id, name, vertices, segments, arrays=_arrays(arrays, counts), **common
            )
        )

    def add_surface(self, id, name, vertices, triangles, *, arrays=None, parent=None) -> None:
        common = self._common(id, parent)
        counts = {"vertex": len(_rows(vertices)), "cell": len(np.asarray(triangles))}
        self._built.append(
            objects.build_surface(
                id, name, vertices, triangles, arrays=_arrays(arrays, counts), **common
            )
        )

    def add_block_model(
        self, id, name, origin, cell_size, shape, *, arrays=None, parent=None
    ) -> None:
        common = self._common(id, parent)
        nx, ny, nz = (int(c) for c in shape)
        sizes = np.broadcast_to(np.asarray(cell_size, dtype=np.float64), (3,))
        counts = {"vertex": (nx + 1) * (ny + 1) * (nz + 1), "cell": nx * ny * nz}
        self._built.append(
            objects.build_block_model(
                id,
                name,
                corner=origin,
                cell_sizes=sizes,
                cells=(nx, ny, nz),
                arrays=_arrays(arrays, counts),
                **common,
            )
        )

    def add_structured_grid(self, id, name, axes, *, arrays=None, parent=None) -> None:
        """Add a grid. `axes` is three 1-D arrays (x, y, z) of true coordinates."""
        common = self._common(id, parent)
        xs, ys, zs = (np.asarray(a, dtype=np.float64) for a in axes)
        zz, yy, xx = np.meshgrid(zs, ys, xs, indexing="ij")
        vertices = np.column_stack([xx.ravel(), yy.ravel(), zz.ravel()])
        dimensions = (len(xs), len(ys), len(zs))
        counts = {
            "vertex": len(vertices),
            "cell": max(len(xs) - 1, 0) * max(len(ys) - 1, 0) * max(len(zs) - 1, 0),
        }
        self._built.append(
            objects.build_structured_grid(
                id,
                name,
                dimensions,
                vertices,
                arrays=_arrays(arrays, counts),
                **common,
            )
        )

    def add_tetra_mesh(self, id, name, vertices, tetrahedra, *, arrays=None, parent=None) -> None:
        common = self._common(id, parent)
        counts = {"vertex": len(_rows(vertices)), "cell": len(np.asarray(tetrahedra))}
        self._built.append(
            objects.build_tetra_mesh(
                id,
                name,
                vertices,
                tetrahedra,
                arrays=_arrays(arrays, counts),
                **common,
            )
        )

    def add_orientations(
        self, id, name, points, dip, dip_direction, *, polarity=None, parent=None
    ) -> None:
        common = self._common(id, parent)
        common.pop("revision")
        built = objects.build_orientations(
            id,
            name,
            points,
            dip=dip,
            dip_direction=dip_direction,
            polarity=polarity,
            group_id=f"{id}/orientation",
            group_name="Orientation",
            revision=1,
            **common,
        )
        self._built.append(built)

    def add_drillholes(
        self, id, name, collars, surveys, *, intervals=None, samples=None, parent=None
    ) -> None:
        """Add drillholes. `id` and `name` make a group; each hole is its child.

        The hole ids come from the `id` column of `collars`. If an id is used
        twice, ValueError is raised and the pack does not change.
        """
        parent = self._check_parent(parent)
        built = objects.build_drillholes(
            collars=collars,
            surveys=surveys,
            intervals=intervals,
            samples=samples,
            origin=self.origin,
            parent=id,
            revision=1,
        )
        # Check all the ids before the pack changes (all or nothing).
        new_ids = [id] + [item.entry["id"] for item in built]
        seen = set()
        for object_id in new_ids:
            if object_id in seen or object_id in self._ids or object_id == GROUP_ROOT:
                raise ValueError(f"the id {object_id!r} is used twice")
            seen.add(object_id)
        group = objects.build_group(
            id, name, arrays={}, origin=self.origin, parent=parent, revision=1, edit=[]
        )
        self._ids.update(new_ids)
        self._built.append(group)
        self._built.extend(built)

    def set_views(self, views: list[dict]) -> None:
        """Set the saved views: a list of {"name": text, "camera": dict}."""
        self._views = [
            {
                "name": str(view["name"]),
                "camera": None if view["camera"] is None else dict(view["camera"]),
            }
            for view in views
        ]

    def write_html(
        self, path, *, side_file=False, poster: bytes | None = None, template=None
    ) -> PackResult:
        """Write the HTML file, and the side file if `side_file` is set."""
        path = Path(path)
        template_path = assemble.find_template(template)
        hello = frames.encode_frame(
            {
                "version": dict(objects.PROTOCOL_VERSION),
                "type": "hello",
                "application": dict(APPLICATION),
                "crs": self.crs,
                "origin": list(self.origin),
                "buffers": [],
            },
            [],
        )
        all_frames = [hello]
        for item in self._built:
            all_frames.extend(item.frames)
        part, count, crc = manifest.frame_part(all_frames)
        info = {"count": count, "bytes": len(part), "crc32": crc}
        location = "side" if side_file else "embedded"
        document = manifest.make_manifest(
            title=self.title,
            crs=self.crs,
            origin=self.origin,
            protocol=objects.PROTOCOL_VERSION,
            built=self._built,
            frames_info=info,
            views=self._views,
            poster=poster,
            location=location,
        )
        text = assemble.assemble_html(
            template_path.read_text(encoding="utf-8"),
            document,
            None if side_file else part,
        )
        encoded_text = text.encode(
            "utf-8"
        )  # before the file is opened: a bad name must not truncate it
        path.write_bytes(encoded_text)
        side = None
        if side_file:
            side = path.with_suffix(".gvframes")
            side.write_bytes(assemble.gzip_frames(part))
        warnings = []
        warning = assemble.size_warning(len(encoded_text))
        if warning is not None:
            warnings.append(warning)
        return PackResult(path, side, warnings)


def _rows(vertices) -> np.ndarray:
    """Return the vertices as an (n, 3) array."""
    return np.asarray(vertices).reshape(-1, 3)


def _arrays(arrays, counts: dict) -> dict:
    """Make the array specs of the builders from a dict of name to values.

    A value that is a dict is a full spec and is kept. Any other value is a
    1-D array. Its type comes from its dtype, and its association from its
    length and the counts of the object. When the vertex count and the cell
    count are equal, the vertex association wins. The id of such an array is
    `a<index>` (its place in `arrays`). If it is the same as the id of a dict
    spec, ValueError is raised.
    """
    out = {}
    spec_ids = {v["id"] for v in (arrays or {}).values() if isinstance(v, dict) and "id" in v}
    for index, (name, values) in enumerate((arrays or {}).items()):
        if isinstance(values, dict):
            out[name] = values
            continue
        array = np.asarray(values)
        if array.dtype.kind == "b":
            data_type = "boolean"
        elif array.dtype.kind in "iu":
            data_type = "integer"
        elif array.dtype.kind == "f":
            data_type = "float"
        else:
            data_type = "text"
        # Vertex arrays first, so that the choice is stable when counts are equal.
        matches = [a for a in ("vertex", "cell", "object") if counts.get(a) == len(array)]
        if not matches:
            raise ValueError(f"array {name!r} has {len(array)} values, the object has {counts}")
        if f"a{index}" in spec_ids:
            raise ValueError(f"the automatic id 'a{index}' of array {name!r} is used twice")
        out[name] = {
            "id": f"a{index}",
            "buffer": f"a{index}",
            "association": matches[0],
            "data_type": data_type,
            "values": array,
        }
    return out
