"""Copied from geoviewer tools/model_pack at commit 84158cc3 (see ../README.md).

Make the manifest of a model bundle and the frame part."""

import base64
import struct
import zlib

FORMAT = {"major": 1, "minor": 0}
DEFAULT_VIEW = "Start"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def frame_part(frames: list[bytes]) -> tuple[bytes, int, int]:
    """Return the frame part, the frame count and the CRC-32 of the part.

    Each frame has a 4-byte little-endian length prefix.
    """
    part = b"".join(struct.pack("<I", len(frame)) + frame for frame in frames)
    return part, len(frames), zlib.crc32(part) & 0xFFFFFFFF


def _object(entry: dict) -> dict:
    """Return a manifest object with every key present."""
    out = dict(entry)
    out.setdefault("group", None)
    out.setdefault("bounds", None)
    return out


def _poster(png: bytes | None) -> dict | None:
    """Return the poster block of a PNG image, or None when there is none."""
    if png is None:
        return None
    if not png.startswith(PNG_SIGNATURE):
        raise ValueError("the poster is not a PNG image")
    return {"mime": "image/png", "base64": base64.b64encode(png).decode("ascii")}


def make_manifest(
    *,
    title: str,
    crs: str,
    origin: list[float],
    protocol: dict,
    built: list,
    frames_info: dict,
    views: list[dict],
    poster: bytes | None,
    location: str,
    created: str | None = None,
) -> dict:
    """Return the manifest dict of a model bundle.

    `frames_info` describes the raw frame part, before the gzip step.
    """
    frames = dict(frames_info)
    frames["location"] = location
    return {
        "format": dict(FORMAT),
        "protocol": dict(protocol),
        "title": title,
        "created": created,
        "crs": crs,
        "origin": list(origin),
        "frames": frames,
        "objects": [_object(item.entry) for item in built],
        "views": list(views) or [{"name": DEFAULT_VIEW, "camera": None}],
        "poster": _poster(poster),
    }
