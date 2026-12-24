"""Copied from geoviewer tools/model_pack at commit 84158cc3 (see ../README.md).

Put the manifest and the frames into the HTML template."""

import base64
import gzip
import json
import os
from pathlib import Path

MANIFEST_MARKER = "<!--GV:MANIFEST-->"
FRAMES_MARKER = "<!--GV:FRAMES-->"
TEMPLATE_ENV = "LOOP3D_MODEL_VIEWER_TEMPLATE"
TEMPLATE_NAME = "model-viewer.template.html"
TEMPLATE_MISSING = (
    "the page template is missing: build it with python3 scripts/build_model_viewer.py"
)
SIZE_LIMIT = 100 * 1024 * 1024


def _replace_once(template: str, marker: str, text: str) -> str:
    """Replace the one marker in the template with text.

    Raise ValueError if the marker is missing or occurs more than once.
    """
    count = template.count(marker)
    if count != 1:
        raise ValueError(f"the template must hold the marker {marker} once, found {count}")
    return template.replace(marker, text)


def assemble_html(template: str, manifest: dict, frames: bytes | None) -> str:
    """Return the final HTML text."""
    try:
        dumped = json.dumps(manifest, separators=(",", ":"), ensure_ascii=False, allow_nan=False)
    except ValueError as error:
        raise ValueError(
            "the manifest holds a NaN or an infinite number (check the origin, "
            f"the camera and the cell sizes): {error}"
        ) from error
    json_text = dumped.replace("&", "\\u0026").replace("<", "\\u003c")
    manifest_element = f'<script id="gv-manifest" type="application/json">{json_text}</script>'
    if frames is None:
        frames_element = ""
    else:
        encoded = base64.b64encode(gzip_frames(frames)).decode("ascii")
        frames_element = (
            '<script id="gv-frames" type="text/plain" '
            f'data-encoding="gzip-base64">{encoded}</script>'
        )
    html = _replace_once(template, MANIFEST_MARKER, manifest_element)
    return _replace_once(html, FRAMES_MARKER, frames_element)


def gzip_frames(frames: bytes) -> bytes:
    """Return the frames compressed with gzip."""
    return gzip.compress(frames, 6, mtime=0)


def find_template(explicit=None) -> Path:
    """Return the path of the page template.

    Search order: the explicit argument, the environment variable
    LOOP3D_MODEL_VIEWER_TEMPLATE, then model_pack/data/.
    Raise FileNotFoundError if no file is found.
    """
    if explicit is not None:
        path = Path(explicit)
        if path.is_file():
            return path
        raise FileNotFoundError(f"{TEMPLATE_MISSING} (not found: {path})")
    env_value = os.environ.get(TEMPLATE_ENV)
    if env_value:
        path = Path(env_value)
        if path.is_file():
            return path
    default = Path(__file__).resolve().parent / "data" / TEMPLATE_NAME
    if default.is_file():
        return default
    raise FileNotFoundError(TEMPLATE_MISSING)


def size_warning(n: int) -> str | None:
    """Return a warning text if n bytes is more than 100 MB, else None."""
    if n > SIZE_LIMIT:
        return (
            f"the HTML file is {n} bytes, more than 100 MB: " "some browsers can be slow to open it"
        )
    return None
