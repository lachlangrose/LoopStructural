"""Copied from geoviewer tools/model_pack at commit 84158cc3 (see ../README.md).

Encode and split the binary frames of the loop3d protocol."""

import json
import math
import struct

DTYPE_SIZE = {"f32": 4, "f64": 8, "u32": 4, "i32": 4, "u8": 1}


def encode_frame(header: dict, buffers: list[bytes]) -> bytes:
    """Return one frame for a header and its buffers."""
    header_bytes = json.dumps(header, separators=(",", ":")).encode("utf-8")
    return struct.pack("<I", len(header_bytes)) + header_bytes + b"".join(buffers)


def decode_frame(frame: bytes) -> tuple[dict, list[bytes]]:
    """Return the header and the buffers of one frame.

    Raise ValueError if the sizes in the frame do not add up.
    """
    if len(frame) < 4:
        raise ValueError("the frame is shorter than its header length")
    (header_len,) = struct.unpack_from("<I", frame, 0)
    offset = 4 + header_len
    if offset > len(frame):
        raise ValueError("the header is longer than the frame")
    header = json.loads(frame[4:offset].decode("utf-8"))
    buffers = []
    for entry in header.get("buffers", []):
        try:
            size = math.prod(entry["shape"]) * DTYPE_SIZE[entry["dtype"]]
        except KeyError as error:
            raise ValueError(f"unknown buffer field: {error}") from error
        if offset + size > len(frame):
            raise ValueError("a buffer is longer than the frame")
        buffers.append(frame[offset : offset + size])
        offset += size
    if offset != len(frame):
        raise ValueError("the buffer sizes do not match the frame")
    return header, buffers


def split_frames(data: bytes) -> list[bytes]:
    """Split a byte string into its frames.

    Each frame has a 4-byte little-endian length before it. Raise ValueError
    if the data ends inside a length or inside a frame.
    """
    frames = []
    offset = 0
    while offset < len(data):
        if offset + 4 > len(data):
            raise ValueError("the data ends inside a length prefix")
        (length,) = struct.unpack_from("<I", data, offset)
        offset += 4
        if offset + length > len(data):
            raise ValueError("the data ends inside a frame")
        frames.append(data[offset : offset + length])
        offset += length
    return frames
