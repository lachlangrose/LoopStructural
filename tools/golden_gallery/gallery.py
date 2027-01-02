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


STRATI_KINDS = ("foliation", "folded_foliation")
FIELD_KINDS = STRATI_KINDS + ("fault", "domain_fault", "fold_frame", "folded_fold_frame")


def field_names(recipe: dict) -> List[str]:
    """Return the features whose scalar field the engine block model holds.

    The stratigraphic fields only (the faults are shown as surfaces); all fields if the
    recipe has no foliation. Each field adds about 2 MB to the page.
    """
    features = recipe["model"]["features"]
    strati = [f["name"] for f in features if f.get("kind") in STRATI_KINDS]
    return strati or [f["name"] for f in features if f.get("kind") in FIELD_KINDS]


def main_field(recipe: dict) -> Optional[str]:
    """Return the stratigraphic field to colour by when there are no units.

    The first group of the column if it has one, else the last foliation.
    """
    groups = (recipe["model"].get("stratigraphic_column") or {}).get("group_mapping") or {}
    names = [f["name"] for f in recipe["model"]["features"]]
    for name in groups.values():
        if name in names:
            return name
    folis = [
        f["name"]
        for f in recipe["model"]["features"]
        if f.get("kind") in ("foliation", "folded_foliation")
    ]
    return folis[-1] if folis else (names[0] if names else None)


def _block(pack, oid, name, parent, origin, size, cells, arrays) -> None:
    """Add a block model (cell arrays x fastest, as float32) to a group."""
    pack.add_block_model(
        oid,
        name,
        np.asarray(origin, dtype=float),
        np.asarray(size, dtype=float),
        cells,
        arrays={
            key: {
                "id": key,
                "buffer": key,
                "association": "cell",
                "data_type": "float",
                "values": np.asarray(values, dtype=np.float32),
            }
            for key, values in arrays.items()
        },
        parent=parent,
    )


def _units(ids) -> np.ndarray:
    """Return unit ids as floats. A cell with no unit (id < 0) is NaN, drawn grey.

    An integer id for "no unit" would stretch the colour range over the real units.
    """
    ids = np.asarray(ids)
    return np.where(ids < 0, np.nan, ids).astype(np.float32)


def _has_units(unit: np.ndarray) -> bool:
    """Return True if the cells hold more than one unit."""
    return len(np.unique(unit[np.isfinite(unit)])) > 1


@dataclass
class Start:
    """The first view of a page: colour array by object name, objects to hide."""

    colour: Dict[str, str] = field(default_factory=dict)
    hide: List[str] = field(default_factory=list)
    # True if the reference shows its units or the main stratigraphic field.
    reference_main: bool = False


def add_reference(pack: ModelPack, case_dir: Path, recipe: dict, box, start: Start) -> List[str]:
    """Add the group of the stored Python reference. Return notes for the index."""
    notes = []
    pack.add_group("reference", "Reference (Python)")
    with np.load(case_dir / "reference.npz", allow_pickle=False) as ref:
        ids = ref["ids"]  # (nx, ny, nz), x slowest
        surface_points = {
            k[len("surface::") :]: ref[k] for k in ref.files if k.startswith("surface::")
        }
    unit = _units(ids.ravel(order="F"))  # x fastest
    size = (box[1] - box[0]) / np.asarray(ids.shape)
    _block(
        pack, "ref-block", "Reference units", "reference", box[0], size, ids.shape, {"unit": unit}
    )
    fields = {}
    surfaces_path = case_dir / "surfaces.npz"
    if surfaces_path.exists():
        with np.load(surfaces_path, allow_pickle=False) as s:
            nodes = tuple(int(n) for n in s["nsteps"])
            fields = {k[len("nodes__") :]: s[k] for k in s.files if k.startswith("nodes__")}
            origin, maximum = s["origin"], s["maximum"]
    if fields:
        # Values at the nodes of the surface grid: one cell centred on each node.
        step = (maximum - origin) / (np.asarray(nodes) - 1)
        _block(
            pack,
            "ref-fields",
            "Reference fields (surface grid)",
            "reference",
            origin - step / 2,
            step,
            nodes,
            fields,
        )
    main = main_field(recipe)
    start.reference_main = _has_units(unit) or main in fields
    if _has_units(unit):
        start.colour["Reference units"] = "unit"
        if fields:
            start.hide.append("Reference fields (surface grid)")
    else:
        notes.append("reference has no units")
        start.hide.append("Reference units")
    if fields:
        start.colour["Reference fields (surface grid)"] = (
            main if main in fields else next(iter(fields))
        )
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


def add_engine(pack: ModelPack, model, recipe: dict, start: Start) -> None:
    """Add the group of the engine build: block model (units and fields) and surfaces."""
    pack.add_group("engine", "Engine (Rust)")
    block = model.block_model(cells=GRID_CELLS, features=field_names(recipe))
    data = block["data"]
    unit = _units(data["unit_id"])
    fields = {
        k: v
        for k, v in data.items()
        if block["association"].get(k) == "cell" and k not in ("unit_id", "unit")
    }
    _block(
        pack,
        "eng-block",
        "Engine block model",
        "engine",
        block["origin"],
        block["cell_sizes"],
        tuple(block["cells"]),
        {"unit": unit, **fields},
    )
    main = main_field(recipe)
    if _has_units(unit) or not fields:
        start.colour["Engine block model"] = "unit"
    else:
        start.colour["Engine block model"] = main if main in fields else next(iter(fields))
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
    start = Start()
    info.notes += add_reference(pack, case_dir, recipe, box, start)
    if engine:
        began = time.perf_counter()
        with tempfile.TemporaryDirectory() as work:
            try:
                model = build_engine(case_dir, Path(work), threads)
                add_engine(pack, model, recipe, start)
                info.engine = "built"
            except Exception as error:
                info.engine = "failed"
                info.engine_error = f"{type(error).__name__}: {error}"
                pack.add_group("engine", "Engine (Rust): build failed, see the index")
                traceback.print_exc()
        info.engine_seconds = time.perf_counter() - began
    # The two groups overlap: show the engine first unless the reference shows the model.
    if engine and start.reference_main:
        start.hide.append("Engine (Rust)")
    elif engine and info.engine == "built":
        name = "Reference fields (surface grid)"
        if name in start.colour and name not in start.hide:
            start.hide.append(name)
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
    add_startup(path, start)
    info.notes += result.warnings
    info.page_bytes = path.stat().st_size


# The pack format has no default colouring or visibility: each object starts visible,
# opaque and with no colour array. This script makes the first choices through the page's
# own controls once the model is loaded, so the controls show them. START is the JSON of
# a Start: the colour array of each block model, and the objects to untick.
STARTUP_SCRIPT = """<script>
(function () {
  var START = __START__;
  function rows() { return Array.from(document.querySelectorAll("button.object-name")); }
  function row(name) { return rows().find(function (b) { return b.textContent === name; }); }
  function setColour(name, array) {
    var button = row(name);
    if (!button) return false;
    button.click();
    var select = document.querySelector(".properties select");
    if (!select || !Array.from(select.options).some(function (o) { return o.value === array; })) return false;
    select.value = array;
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }
  var tries = 0;
  var timer = setInterval(function () {
    tries += 1;
    var loading = document.body.innerText.indexOf("Loading the model") >= 0;
    if (loading || rows().length === 0) { if (tries > 600) clearInterval(timer); return; }
    clearInterval(timer);
    var last = null;
    Object.keys(START.colour).forEach(function (name) {
      if (setColour(name, START.colour[name])) last = name;
    });
    START.hide.forEach(function (name) {
      var box = document.querySelector('input[aria-label="Show ' + name + '"]');
      if (box && box.checked) box.click();
    });
    // Leave a visible block model selected, its control showing its colour array.
    var shown = Object.keys(START.colour).filter(function (n) { return START.hide.indexOf(n) < 0; });
    var pick = shown.length ? shown[0] : last;
    if (pick && row(pick)) {
      row(pick).click();
      var select = document.querySelector(".properties select");
      if (select) select.value = START.colour[pick];
    }
  }, 200);
})();
</script>
"""


def add_startup(path: Path, start: Start) -> None:
    """Put STARTUP_SCRIPT, with the start choices, before the last </body> of a page."""
    import json

    text = path.read_text(encoding="utf-8")
    at = text.rfind("</body>")
    if at < 0:
        raise ValueError(f"{path}: the page has no </body>")
    config = json.dumps({"colour": start.colour, "hide": start.hide}).replace("<", "\\u003c")
    script = STARTUP_SCRIPT.replace("__START__", config)
    path.write_text(text[:at] + script + text[at:], encoding="utf-8")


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
