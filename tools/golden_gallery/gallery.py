"""Write a browsable gallery of the golden model cases.

Each case page holds the stored Python reference and the Rust engine build of
the same case, as two groups of one loop3d model viewer page. The index page
lists the cases with their tags and test status.

Run from the repository root::

    python -m tools.golden_gallery --out dist/golden-gallery [--case ID ...] [--no-engine]
"""

from __future__ import annotations

import argparse
import html
import importlib
import subprocess
import sys
import tempfile
import time
import traceback
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

import numpy as np
import pandas as pd
import yaml

from .model_pack import ModelPack

ROOT = Path(__file__).resolve().parents[2]
CASES_DIR = ROOT / "tests" / "model_golden" / "cases"
TEMPLATE = Path(__file__).parent / "template" / "model-viewer.template.html"
# The grid of the stored references (tests/model_golden/measures.py GRID_CELLS).
GRID_CELLS: Tuple[int, int, int] = (100, 100, 50)
# Unit colours by unit id (tab10), used when the recipe gives no RGB colour.
PALETTE = [
    (31, 119, 180),
    (255, 127, 14),
    (44, 160, 44),
    (214, 39, 40),
    (148, 103, 189),
    (140, 86, 75),
    (227, 119, 194),
    (127, 127, 127),
    (188, 189, 34),
    (23, 190, 207),
]
# The viewer needs value-map ids >= 0, so a negative unit id (no unit) gets this id.
NO_UNIT_ID = 65535
NO_UNIT_COLOUR = [40, 40, 40, 255]


@dataclass
class CaseInfo:
    """What the index shows for one case."""

    case_id: str
    tags: List[str]
    tier: str
    known_failure: Optional[str]
    engine: str = "not run"
    engine_error: Optional[str] = None
    engine_seconds: Optional[float] = None
    page_bytes: int = 0
    notes: List[str] = field(default_factory=list)


def known_failures() -> Dict[str, str]:
    """Return the xfail cases of the golden tests, with their reasons."""
    try:
        mod = importlib.import_module("tests.model_golden.test_example_cases")
    except Exception as error:  # the tests need LoopStructural; the gallery does not
        print(f"warning: cannot read the known failures: {error}", file=sys.stderr)
        return {}
    out = {c: str(mod._NAN_GRADIENT_DEFECT.kwargs["reason"]) for c in mod._XFAIL_CASES}
    out.update(mod._BASE_DEFECT_CASES)
    return out


def _rgba(colour, index: int) -> List[int]:
    """Return an RGBA list for a recipe colour (an RGB list of 0..1), else a palette colour."""
    if isinstance(colour, (list, tuple)) and len(colour) >= 3:
        return [int(round(float(c) * 255)) for c in colour[:3]] + [255]
    return list(PALETTE[index % len(PALETTE)]) + [255]


def reference_units(recipe: dict) -> List[dict]:
    """Return the value map (id, name, colour) of the units of a version 2 recipe."""
    elements = recipe["model"].get("stratigraphic_column", {}).get("elements", [])
    units = [e for e in elements if "id" in e]
    return [
        {"id": int(u["id"]), "name": str(u["name"]), "colour": _rgba(u.get("colour"), int(u["id"]))}
        for u in units
    ]


def _value_map(units: List[dict], ids: np.ndarray) -> List[dict]:
    """Return the value map, with an entry for the ids that have no unit."""
    out = list(units)
    known = {u["id"] for u in units}
    for value in np.unique(ids):
        if int(value) not in known:
            name = "no unit" if int(value) == NO_UNIT_ID else f"id {int(value)}"
            out.append({"id": int(value), "name": name, "colour": NO_UNIT_COLOUR})
    return out


def _block(pack, gid, prefix, origin, maximum, cells, ids, units) -> None:
    """Add a block model of unit ids (x fastest) to a group."""
    ids = np.where(np.asarray(ids) < 0, NO_UNIT_ID, ids).astype(np.int32)
    value_map = _value_map(units, ids)
    origin = np.asarray(origin, dtype=float)
    size = (np.asarray(maximum, dtype=float) - origin) / np.asarray(cells)
    pack.add_block_model(
        f"{prefix}-block",
        "Block model (unit)",
        origin,
        size,
        cells,
        arrays={
            "unit": {
                "id": "unit",
                "buffer": "unit",
                "association": "cell",
                "data_type": "integer",
                "values": ids,
                "value_map": value_map,
            }
        },
        parent=gid,
    )


def add_reference(pack: ModelPack, case_dir: Path, recipe: dict, box) -> List[str]:
    """Add the group of the stored Python reference. Return notes for the index."""
    notes = []
    pack.add_group("reference", "Reference (Python)")
    with np.load(case_dir / "reference.npz", allow_pickle=False) as ref:
        ids = ref["ids"]  # (nx, ny, nz), x slowest
        surface_points = {
            k[len("surface::") :]: ref[k] for k in ref.files if k.startswith("surface::")
        }
    flat = ids.ravel(order="F")  # x fastest
    _block(
        pack,
        "reference",
        "ref",
        box[0],
        box[1],
        ids.shape,
        flat,
        reference_units(recipe),
    )
    surfaces_path = case_dir / "surfaces.npz"
    if surfaces_path.exists():
        pack.add_group("ref-surfaces", "Surfaces", parent="reference")
        with np.load(surfaces_path, allow_pickle=False) as s:
            for i, name in enumerate(s["surface_names"]):
                v, t = s[f"v{i}"], s[f"t{i}"]
                if len(v) and len(t):
                    pack.add_surface(
                        f"ref-s{i}",
                        f"{name} ({s[f'feature{i}']}={float(s[f'value{i}']):g})",
                        v,
                        t,
                        parent="ref-surfaces",
                    )
    else:
        # Only vertex samples are stored (measures.py _surface); show them as points.
        notes.append("reference surfaces are vertex samples")
        pack.add_group("ref-surfaces", "Surface samples (points)", parent="reference")
        for i, (key, verts) in enumerate(sorted(surface_points.items())):
            name = key.partition("@")[0]
            if name.endswith(("__1", "__2")):  # fault frame coordinates 1 and 2
                continue
            pack.add_points(f"ref-p{i}", key, verts, parent="ref-surfaces")
    return notes


def build_engine(case_dir: Path, work: Path, threads: int):
    """Convert the version 2 recipe and build it with the Rust engine."""
    import loop_model_core as lm

    out = work / "recipe.yaml"
    cli = [sys.executable, "-c", "import sys, loop_model_core as m; sys.exit(m._cli_main())"]
    result = subprocess.run(
        [*cli, "convert", str(case_dir / "recipe.yaml"), str(out)], capture_output=True, text=True
    )
    if result.returncode != 0:
        raise RuntimeError(f"convert failed:\n{result.stderr.strip()}")
    model = lm.Model.from_file(str(out), threads=threads)
    report = model.update()
    if report.get("blocked"):
        raise RuntimeError(f"blocked features: {report['blocked']}")
    return model


def add_engine(pack: ModelPack, model, recipe_units: List[dict]) -> None:
    """Add the group of the engine build: block model and surfaces."""
    pack.add_group("engine", "Engine (Rust)")
    block = model.block_model(cells=GRID_CELLS)
    ids = np.asarray(block["data"]["unit_id"])
    by_name = {u["name"]: u["colour"] for u in recipe_units}
    units = [
        {
            "id": int(e["id"]),
            "name": str(e["name"]),
            "colour": by_name.get(str(e["name"]), _rgba(None, int(e["id"]))),
        }
        for e in block.get("value_maps", {}).get("unit_id", [])
    ]
    origin = np.asarray(block["origin"], dtype=float)
    maximum = origin + np.asarray(block["cell_sizes"]) * np.asarray(block["cells"])
    _block(pack, "engine", "eng", origin, maximum, tuple(block["cells"]), ids, units)
    pack.add_group("eng-surfaces", "Surfaces", parent="engine")
    surfaces = model.stratigraphic_surfaces()["surfaces"] + model.fault_surfaces()["surfaces"]
    for i, s in enumerate(surfaces):
        v, t = np.asarray(s["vertices"]), np.asarray(s["triangles"])
        if len(v) and len(t):
            feature = s["data"].get("feature", [""])[0]
            value = float(np.asarray(s["data"].get("value", [np.nan]))[0])
            pack.add_surface(
                f"eng-s{i}", f"{s['name']} ({feature}={value:g})", v, t, parent="eng-surfaces"
            )


def dip_and_direction(normals: np.ndarray) -> Tuple[np.ndarray, np.ndarray]:
    """Return dip and dip direction (degrees) of plane normals (the up normal is used)."""
    n = np.where(normals[:, 2:3] < 0, -normals, normals)
    length = np.linalg.norm(n, axis=1)
    length[length == 0] = 1.0
    dip = np.degrees(np.arccos(np.clip(n[:, 2] / length, 0.0, 1.0)))
    direction = np.degrees(np.arctan2(n[:, 0], n[:, 1])) % 360.0
    return dip, direction


def _num(frame: pd.DataFrame, column: str) -> np.ndarray:
    if column not in frame.columns:
        return np.full(len(frame), np.nan)
    return pd.to_numeric(frame[column], errors="coerce").to_numpy(dtype=float)


def add_data(pack: ModelPack, case_dir: Path) -> None:
    """Add the input data: value points and orientations (dip, dip direction)."""
    frame = pd.read_csv(case_dir / "data.csv")
    xyz = np.column_stack([_num(frame, c) for c in "XYZ"])
    feature = frame.get("feature_name", pd.Series([""] * len(frame))).astype(str).to_numpy()
    finite = np.isfinite(xyz).all(axis=1)
    pack.add_group("data", "Input data")
    value = _num(frame, "val")
    bound = np.isfinite(_num(frame, "l")) | np.isfinite(_num(frame, "u"))
    rows = finite & (np.isfinite(value) | bound)
    if rows.any():
        pack.add_points(
            "data-points",
            "Value points",
            xyz[rows],
            arrays={"value": value[rows].astype(np.float32), "feature": feature[rows]},
            parent="data",
        )
    dips, dirs, where = [], [], []
    for cols in (("nx", "ny", "nz"), ("gx", "gy", "gz")):
        n = np.column_stack([_num(frame, c) for c in cols])
        r = finite & np.isfinite(n).all(axis=1)
        if r.any():
            d, a = dip_and_direction(n[r])
            dips.append(d), dirs.append(a), where.append(np.flatnonzero(r))
    dip, strike = _num(frame, "dip"), _num(frame, "strike")
    r = finite & np.isfinite(dip) & np.isfinite(strike)
    if r.any():  # right-hand rule: the dip direction is the strike plus 90
        dips.append(dip[r]), dirs.append((strike[r] + 90.0) % 360.0), where.append(
            np.flatnonzero(r)
        )
    if where:
        idx = np.concatenate(where)
        pack.add_orientations(
            "data-orientations",
            "Orientations",
            xyz[idx],
            np.concatenate(dips),
            np.concatenate(dirs),
            parent="data",
        )


def write_case(case_id: str, out_dir: Path, info: CaseInfo, engine: bool, threads: int) -> None:
    """Write the page of one case."""
    case_dir = CASES_DIR / case_id
    recipe = yaml.safe_load((case_dir / "recipe.yaml").read_text(encoding="utf-8"))
    bbox = recipe["model"]["bounding_box"]
    box = (np.asarray(bbox["origin"], dtype=float), np.asarray(bbox["maximum"], dtype=float))
    pack = ModelPack(f"Golden case {case_id}", origin=tuple(box[0]))
    info.notes += add_reference(pack, case_dir, recipe, box)
    if engine:
        start = time.perf_counter()
        with tempfile.TemporaryDirectory() as work:
            try:
                model = build_engine(case_dir, Path(work), threads)
                add_engine(pack, model, reference_units(recipe))
                info.engine = "built"
            except Exception as error:
                info.engine = "failed"
                info.engine_error = f"{type(error).__name__}: {error}"
                pack.add_group("engine", "Engine (Rust): build failed, see the index")
                traceback.print_exc()
        info.engine_seconds = time.perf_counter() - start
    add_data(pack, case_dir)
    centre = (box[0] + box[1]) / 2
    distance = float(np.linalg.norm(box[1] - box[0])) * 1.6
    pack.set_views(
        [
            {
                "name": "Overview",
                "camera": {
                    "target": centre.tolist(),
                    "azimuth": 30,
                    "elevation": 30,
                    "distance": distance,
                },
            },
            {
                "name": "Plan",
                "camera": {
                    "target": centre.tolist(),
                    "azimuth": 0,
                    "elevation": 90,
                    "distance": distance,
                },
            },
        ]
    )
    path = out_dir / f"{case_id}.html"
    result = pack.write_html(path, template=TEMPLATE)
    info.notes += result.warnings
    info.page_bytes = path.stat().st_size


def case_info(case_id: str, failures: Dict[str, str]) -> CaseInfo:
    """Read the tags and the tier of a case."""
    import json

    ref = json.loads((CASES_DIR / case_id / "reference.json").read_text(encoding="utf-8"))
    tier = "fast" if case_id.startswith("an_") else "slow (golden_slow)"
    return CaseInfo(case_id, list(ref.get("tags", [])), tier, failures.get(case_id))


def write_index(out_dir: Path, infos: List[CaseInfo], engine: bool) -> Path:
    """Write index.html: one row per case."""
    rows = []
    for i in infos:
        status = (
            f'<span class="bad" title="{html.escape(i.known_failure)}">known failure</span>'
            if i.known_failure
            else '<span class="ok">expected to pass</span>'
        )
        eng = html.escape(i.engine)
        if i.engine_seconds is not None:
            eng += f" ({i.engine_seconds:.1f} s)"
        if i.engine_error:
            eng = f'<span class="bad">{eng}</span><pre>{html.escape(i.engine_error)}</pre>'
        notes = "<br>".join(html.escape(n) for n in i.notes)
        rows.append(
            f"<tr><td><a href=\"{i.case_id}.html\">{i.case_id}</a></td>"
            f"<td>{html.escape(', '.join(i.tags))}</td><td>{html.escape(i.tier)}</td>"
            f"<td>{status}</td><td>{eng}</td><td>{i.page_bytes / 1e6:.1f} MB</td><td>{notes}</td></tr>"
        )
    reasons = "".join(
        f"<li><b>{i.case_id}</b>: {html.escape(i.known_failure)}</li>"
        for i in infos
        if i.known_failure
    )
    page = f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>Golden model gallery</title>
<style>
body {{ font-family: system-ui, sans-serif; margin: 2em; }}
table {{ border-collapse: collapse; }} td, th {{ border: 1px solid #ccc; padding: 4px 8px; text-align: left; vertical-align: top; }}
.bad {{ color: #b00; }} .ok {{ color: #070; }} pre {{ white-space: pre-wrap; max-width: 50em; margin: 0; font-size: 85%; }}
</style></head><body>
<h1>Golden model gallery</h1>
<p>{len(infos)} cases from <code>tests/model_golden/cases</code>. Each page shows the stored
Python reference ({GRID_CELLS[0]}&times;{GRID_CELLS[1]}&times;{GRID_CELLS[2]} unit ids and its surfaces),
{"the Rust engine build of the same recipe on the same grid," if engine else "(engine not run),"}
and the input data. Toggle the groups in the viewer's object tree.</p>
<table><tr><th>Case</th><th>Tags</th><th>Tier</th><th>Golden test</th><th>Engine</th><th>Page</th><th>Notes</th></tr>
{''.join(rows)}
</table>
<h2>Known failures</h2><ul>{reasons}</ul>
</body></html>
"""
    path = out_dir / "index.html"
    path.write_text(page, encoding="utf-8")
    return path


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=ROOT / "dist" / "golden-gallery")
    parser.add_argument("--case", nargs="+", metavar="ID", help="only these cases (default: all)")
    parser.add_argument("--no-engine", action="store_true", help="show the reference only")
    parser.add_argument("--threads", type=int, default=8, help="engine threads")
    args = parser.parse_args(argv)
    known = sorted(p.name for p in CASES_DIR.iterdir() if (p / "reference.npz").exists())
    cases = args.case or known
    unknown = sorted(set(cases) - set(known))
    if unknown:
        parser.error(f"unknown cases {unknown}; known: {known}")
    args.out.mkdir(parents=True, exist_ok=True)
    failures = known_failures()
    infos = []
    for case_id in cases:
        info = case_info(case_id, failures)
        write_case(case_id, args.out, info, not args.no_engine, args.threads)
        print(f"{case_id}: engine {info.engine}, {info.page_bytes / 1e6:.1f} MB", flush=True)
        infos.append(info)
    index = write_index(args.out, infos, not args.no_engine)
    print(f"wrote {index}")
    return 0
